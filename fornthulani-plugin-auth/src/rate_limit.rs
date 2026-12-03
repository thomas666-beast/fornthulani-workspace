//! Per-client rate limiting with a sliding-window counter.
//!
//! ```ignore
//! // whole API: 300 requests / minute / IP
//! let server = server.with_middleware(RateLimit::per_minute(300));
//! // login: 5 attempts / minute / IP (separate counter)
//! router.post("/login", login).with(RateLimit::per_minute(5));
//! ```
//!
//! # Algorithm
//!
//! Sliding-window counter (as used by Cloudflare/nginx-style limiters):
//! for each client we keep the count of the current fixed window and the
//! previous one, and estimate the last `window` as
//! `previous * (1 - elapsed/window) + current`. Unlike a plain fixed
//! window, a client cannot burst `2 * limit` across a boundary; unlike a
//! request log, memory is O(1) per client.
//!
//! # Hardening
//!
//! * IPv6 clients are grouped by /64: one host typically owns a whole /64,
//!   so per-address limits would be trivially bypassed.
//! * IPv4-mapped IPv6 (`::ffff:1.2.3.4`) is folded to IPv4.
//! * `X-Forwarded-For` is ignored unless the peer is a configured trusted
//!   proxy, so clients cannot spoof their address.
//! * Memory is bounded: the table holds at most `max_clients` entries;
//!   stale entries are swept, and if the table is still full new clients
//!   are refused (fail closed) rather than letting an attacker with many
//!   addresses grow memory without bound.
//! * Refused requests do not increase the counter, so a blocked client
//!   regains access once its rate actually drops.
//! * Replies carry `Retry-After`, plus `RateLimit-Limit` /
//!   `RateLimit-Remaining` / `RateLimit-Reset` on every response.

use crate::util::set_if_absent;
use fornthulani::{Middleware, Request, Response, Status, ThulaniError};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash};
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SHARDS: usize = 16;

// ---------------------------------------------------------------------
// client IP resolution
// ---------------------------------------------------------------------

/// How to determine the client address.
///
/// By default only the TCP peer address is used. If fornthulani runs
/// behind a reverse proxy, list the proxy addresses: `X-Forwarded-For` is
/// then walked from the right, skipping trusted hops, and the first
/// untrusted address is the client.
#[derive(Debug, Clone, Default)]
pub struct ClientIp {
    trusted_proxies: Vec<IpAddr>,
}

impl ClientIp {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn trust_proxy(mut self, ip: IpAddr) -> Self {
        self.trusted_proxies.push(canonical(ip));
        self
    }

    fn is_trusted(&self, ip: &IpAddr) -> bool {
        self.trusted_proxies.contains(ip)
    }

    /// The client address, or `None` for requests built without a socket.
    pub fn resolve(&self, req: &Request) -> Option<IpAddr> {
        let mut ip = canonical(req.remote_addr?.ip());
        if !self.is_trusted(&ip) {
            return Some(ip);
        }
        if let Some(xff) = req.header("x-forwarded-for") {
            for hop in xff.rsplit(',') {
                if !self.is_trusted(&ip) {
                    break;
                }
                match hop.trim().parse::<IpAddr>() {
                    Ok(h) => ip = canonical(h),
                    Err(_) => break,
                }
            }
        }
        Some(ip)
    }
}

fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(v6),
        },
        v4 => v4,
    }
}

/// The rate-limit bucket for an address: IPv4 as is, IPv6 by /64.
pub(crate) fn bucket_key(ip: IpAddr) -> IpAddr {
    match canonical(ip) {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        v4 => v4,
    }
}

// ---------------------------------------------------------------------
// limiter core (usable directly, e.g. per-username limits in a controller)
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct Window {
    start: Instant,
    current: u32,
    previous: u32,
}

/// Outcome of one check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub allowed: bool,
    pub limit: u32,
    pub remaining: u32,
    /// Seconds until a request would be allowed (0 if allowed now).
    pub retry_after: u64,
    /// Seconds until the current window ends.
    pub reset: u64,
}

struct LimiterInner<K> {
    limit: u32,
    window: Duration,
    max_per_shard: usize,
    shards: Vec<Mutex<HashMap<K, Window>>>,
    hasher: std::collections::hash_map::RandomState,
}

/// A thread-safe sliding-window limiter keyed by any hashable value.
/// Cheap to clone; clones share counters.
pub struct RateLimiter<K = IpAddr> {
    inner: Arc<LimiterInner<K>>,
}

impl<K> Clone for RateLimiter<K> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<K: Hash + Eq + Clone> RateLimiter<K> {
    /// `limit` requests per `window`.
    pub fn new(limit: u32, window: Duration) -> Self {
        Self::with_capacity(limit, window, 100_000)
    }

    /// Bound the number of tracked keys (default 100 000).
    pub fn with_capacity(limit: u32, window: Duration, max_keys: usize) -> Self {
        assert!(limit > 0, "rate limit must be > 0");
        assert!(!window.is_zero(), "rate-limit window must be > 0");
        Self {
            inner: Arc::new(LimiterInner {
                limit,
                window,
                max_per_shard: (max_keys / SHARDS).max(1),
                shards: (0..SHARDS).map(|_| Mutex::new(HashMap::new())).collect(),
                hasher: Default::default(),
            }),
        }
    }

    fn shard(&self, key: &K) -> &Mutex<HashMap<K, Window>> {
        let h = self.inner.hasher.hash_one(key);
        &self.inner.shards[(h as usize) % SHARDS]
    }

    /// Count one request for `key` and say whether it is allowed.
    pub fn check(&self, key: &K) -> Decision {
        self.check_at(key, Instant::now())
    }

    pub(crate) fn check_at(&self, key: &K, now: Instant) -> Decision {
        let limit = self.inner.limit;
        let window = self.inner.window;
        let mut map = self.shard(key).lock().unwrap_or_else(|e| e.into_inner());

        if !map.contains_key(key) && map.len() >= self.inner.max_per_shard {
            map.retain(|_, w| now.saturating_duration_since(w.start) < window * 2);
            if map.len() >= self.inner.max_per_shard {
                return Decision {
                    allowed: false,
                    limit,
                    remaining: 0,
                    retry_after: window.as_secs().max(1),
                    reset: window.as_secs().max(1),
                };
            }
        }

        let w = map.entry(key.clone()).or_insert(Window {
            start: now,
            current: 0,
            previous: 0,
        });

        // Roll the window forward.
        let elapsed = now.saturating_duration_since(w.start);
        if elapsed >= window {
            let periods = (elapsed.as_nanos() / window.as_nanos()) as u32;
            w.previous = if periods == 1 { w.current } else { 0 };
            w.current = 0;
            w.start += window * periods;
        }

        let win = window.as_secs_f64();
        let into = now.saturating_duration_since(w.start).as_secs_f64();
        let frac = (into / win).min(1.0);
        let estimate = w.previous as f64 * (1.0 - frac) + w.current as f64;
        let reset = (win - into).ceil().max(1.0) as u64;

        if estimate + 1.0 <= limit as f64 {
            w.current += 1;
            let used = estimate + 1.0;
            return Decision {
                allowed: true,
                limit,
                remaining: (limit as f64 - used).floor().max(0.0) as u32,
                retry_after: 0,
                reset,
            };
        }

        // When does the estimate drop to limit - 1?
        let target = (limit - 1) as f64;
        let wait = if (w.current as f64) <= target && w.previous > 0 {
            // within this window: previous*(1-f) + current <= target
            let f_needed = 1.0 - (target - w.current as f64) / w.previous as f64;
            (f_needed - frac).max(0.0) * win
        } else {
            // next window: current becomes previous
            let f_needed = if w.current == 0 {
                0.0
            } else {
                (1.0 - target / w.current as f64).max(0.0)
            };
            (win - into) + f_needed * win
        };
        Decision {
            allowed: false,
            limit,
            remaining: 0,
            retry_after: wait.ceil().max(1.0) as u64,
            reset,
        }
    }

    /// Forget a key (e.g. reset a username's counter after a good login).
    pub fn reset(&self, key: &K) {
        self.shard(key)
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(key);
    }

    /// Number of tracked keys (for metrics).
    pub fn tracked(&self) -> usize {
        self.inner
            .shards
            .iter()
            .map(|s| s.lock().map(|m| m.len()).unwrap_or(0))
            .sum()
    }
}

// ---------------------------------------------------------------------
// middleware
// ---------------------------------------------------------------------

/// Last decision for this request, for the `after` hook's headers.
#[derive(Debug, Clone, Copy)]
pub struct RateLimitInfo(pub Decision);

/// Per-IP rate-limiting middleware.
#[derive(Clone)]
pub struct RateLimit {
    limiter: RateLimiter<IpAddr>,
    ip: ClientIp,
    headers: bool,
}

impl RateLimit {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self {
            limiter: RateLimiter::new(limit, window),
            ip: ClientIp::default(),
            headers: true,
        }
    }

    pub fn per_second(limit: u32) -> Self {
        Self::new(limit, Duration::from_secs(1))
    }

    pub fn per_minute(limit: u32) -> Self {
        Self::new(limit, Duration::from_secs(60))
    }

    pub fn per_hour(limit: u32) -> Self {
        Self::new(limit, Duration::from_secs(3600))
    }

    /// Bound the number of tracked clients (default 100 000).
    pub fn max_clients(mut self, n: usize) -> Self {
        let i = &self.limiter.inner;
        self.limiter = RateLimiter::with_capacity(i.limit, i.window, n);
        self
    }

    /// How to find the client address (trusted proxies).
    pub fn client_ip(mut self, ip: ClientIp) -> Self {
        self.ip = ip;
        self
    }

    /// Emit `RateLimit-*` headers on successful responses (default on).
    pub fn headers(mut self, yes: bool) -> Self {
        self.headers = yes;
        self
    }

    /// The underlying limiter (shared counters).
    pub fn limiter(&self) -> &RateLimiter<IpAddr> {
        &self.limiter
    }
}

fn add_headers(resp: &mut Response, d: &Decision) {
    set_if_absent(resp, "RateLimit-Limit", &d.limit.to_string());
    set_if_absent(resp, "RateLimit-Remaining", &d.remaining.to_string());
    set_if_absent(resp, "RateLimit-Reset", &d.reset.to_string());
}

impl Middleware for RateLimit {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        let Some(ip) = self.ip.resolve(req) else {
            // No socket (in-process dispatch): nothing to limit on.
            return Ok(None);
        };
        let d = self.limiter.check(&bucket_key(ip));
        if !d.allowed {
            let mut resp = Response::text(Status::TOO_MANY_REQUESTS, "Too Many Requests")
                .header("Retry-After", &d.retry_after.to_string());
            add_headers(&mut resp, &d);
            return Err(ThulaniError::Response(Box::new(resp)));
        }
        req.extensions.insert(RateLimitInfo(d));
        Ok(None)
    }

    fn after(&self, req: &Request, resp: &mut Response) {
        if self.headers
            && let Some(RateLimitInfo(d)) = req.extensions.get::<RateLimitInfo>()
        {
            add_headers(resp, d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, SocketAddr};

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn allows_up_to_limit_then_blocks() {
        let l = RateLimiter::new(3, Duration::from_secs(10));
        let t = Instant::now();
        let k = ip("1.2.3.4");
        for i in 0..3 {
            let d = l.check_at(&k, t);
            assert!(d.allowed);
            assert_eq!(d.remaining, 2 - i);
        }
        let d = l.check_at(&k, t);
        assert!(!d.allowed);
        assert!(d.retry_after >= 1);
        assert!(
            l.check_at(&ip("5.6.7.8"), t).allowed,
            "other clients unaffected"
        );
    }

    #[test]
    fn no_double_burst_at_window_boundary() {
        let w = Duration::from_secs(10);
        let l = RateLimiter::new(10, w);
        let t0 = Instant::now();
        let k = ip("1.1.1.1");
        for _ in 0..10 {
            assert!(l.check_at(&k, t0 + Duration::from_millis(9_900)).allowed);
        }
        // Just after the boundary a fixed window would allow 10 more.
        let allowed = (0..10)
            .filter(|_| l.check_at(&k, t0 + Duration::from_millis(10_100)).allowed)
            .count();
        assert!(allowed <= 1, "sliding window allowed {allowed}");
        // After two full windows everything is forgotten.
        assert!(l.check_at(&k, t0 + Duration::from_secs(31)).allowed);
    }

    #[test]
    fn retry_after_is_honest() {
        let w = Duration::from_secs(60);
        let l = RateLimiter::new(5, w);
        let t0 = Instant::now();
        let k = ip("9.9.9.9");
        for _ in 0..5 {
            l.check_at(&k, t0);
        }
        let d = l.check_at(&k, t0);
        assert!(!d.allowed);
        let later = t0 + Duration::from_secs(d.retry_after);
        assert!(l.check_at(&k, later).allowed, "allowed after Retry-After");
    }

    #[test]
    fn bounded_memory_fails_closed() {
        let l = RateLimiter::with_capacity(100, Duration::from_secs(60), SHARDS);
        let t = Instant::now();
        let mut refused = 0;
        for i in 0..200u32 {
            if !l.check_at(&IpAddr::V4(Ipv4Addr::from(i)), t).allowed {
                refused += 1;
            }
        }
        assert!(l.tracked() <= SHARDS);
        assert!(refused > 0);
    }

    #[test]
    fn ipv6_grouped_by_64() {
        assert_eq!(
            bucket_key(ip("2001:db8:1:2:aaaa::1")),
            bucket_key(ip("2001:db8:1:2:ffff::9"))
        );
        assert_ne!(
            bucket_key(ip("2001:db8:1:2::1")),
            bucket_key(ip("2001:db8:1:3::1"))
        );
        assert_eq!(bucket_key(ip("::ffff:1.2.3.4")), ip("1.2.3.4"));
    }

    #[test]
    fn xff_only_from_trusted_proxy() {
        let mut r = Request::new("GET", "/");
        r.remote_addr = Some(SocketAddr::new(ip("10.0.0.1"), 1));
        r.headers
            .insert("x-forwarded-for".into(), "6.6.6.6, 7.7.7.7".into());

        assert_eq!(ClientIp::new().resolve(&r), Some(ip("10.0.0.1")));
        let c = ClientIp::new().trust_proxy(ip("10.0.0.1"));
        assert_eq!(
            c.resolve(&r),
            Some(ip("7.7.7.7")),
            "rightmost untrusted hop"
        );
        let c = c.trust_proxy(ip("7.7.7.7"));
        assert_eq!(c.resolve(&r), Some(ip("6.6.6.6")));

        r.headers.insert("x-forwarded-for".into(), "garbage".into());
        let c = ClientIp::new().trust_proxy(ip("10.0.0.1"));
        assert_eq!(c.resolve(&r), Some(ip("10.0.0.1")));
    }

    #[test]
    fn middleware_429_with_headers() {
        let mw = RateLimit::per_minute(1);
        let mk = || {
            let mut r = Request::new("POST", "/login");
            r.remote_addr = Some(SocketAddr::new(ip("3.3.3.3"), 1));
            r
        };
        let mut r = mk();
        assert!(mw.before(&mut r).unwrap().is_none());
        let mut ok = Response::text(Status::OK, "ok");
        mw.after(&r, &mut ok);
        assert_eq!(ok.get_header("RateLimit-Remaining"), Some("0"));

        let resp = mw.before(&mut mk()).unwrap_err().into_response();
        assert_eq!(resp.status, Status::TOO_MANY_REQUESTS);
        assert!(resp.get_header("Retry-After").is_some());
    }
}
