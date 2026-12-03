//! Database-backed, cookie-identified sessions.
//!
//! ```ignore
//! let store = SqliteStore::open("app.db")?;
//! let server = Server::new(router)
//!     .with_middleware(SessionLayer::new(store));
//!
//! fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
//!     let session = req.session()?;
//!     // ... check the password ...
//!     session.regenerate();                  // stop session fixation
//!     session.insert("user_id", 42)?;
//!     Ok(Response::empty(Status::NO_CONTENT))
//! }
//!
//! fn me(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
//!     let uid: i64 = req.session()?.get("user_id")
//!         .ok_or(ThulaniError::Unauthorized("log in first".into()))?;
//!     ...
//! }
//!
//! fn logout(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
//!     req.session()?.destroy();
//!     Ok(Response::empty(Status::NO_CONTENT))
//! }
//! ```
//!
//! # Security properties
//!
//! * The cookie holds only a 256-bit random id. All data is server-side.
//! * The database stores `sha256(id)`, never the id: a DB dump cannot be
//!   replayed as cookies.
//! * Cookie: `__Host-sid; HttpOnly; Secure; SameSite=Lax; Path=/`.
//!   `__Host-` stops subdomains from planting or overwriting it.
//! * Duplicate session cookies are rejected (cookie tossing).
//! * Malformed ids are rejected before touching the database.
//! * Idle timeout (default 2 h, sliding) **and** absolute timeout
//!   (default 7 days) are both enforced server-side, not just by Max-Age.
//! * [`Session::regenerate`] issues a new id and deletes the old row:
//!   call it on login and on any privilege change.
//! * [`Session::destroy`] deletes the row and clears the cookie.
//! * Anonymous visitors cost nothing: no row and no cookie until data is
//!   written. Idle-expiry refreshes are throttled to one write per half
//!   idle period.
//! * Responses that set a session cookie get `Cache-Control: no-store`
//!   so a shared cache never serves one user's cookie to another.
//!
//! # Limits
//!
//! * Session changes are persisted in the `after` hook, which fornthulani
//!   runs for buffered responses only. Do not modify the session in a
//!   `stream_get` controller.
//! * Concurrent requests of the same session are last-write-wins.

mod store;

#[cfg(feature = "sqlite")]
pub use store::SqliteStore;
pub use store::{MemoryStore, SessionRecord, SessionStore, StoreError};

use crate::cookie::{SameSite, SetCookie, cookie, cookie_values, default_name};
use crate::util::{is_b64url, now_unix, random_token, set_if_absent, sha256_hex};
use fornthulani::{Middleware, Request, Response, Status, ThulaniError};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

/// Max size of serialised session data.
pub const MAX_SESSION_BYTES: usize = 64 * 1024;

#[derive(Debug, Default)]
struct State {
    /// Current id (cookie value), if a session exists.
    id: Option<String>,
    /// Store key of the session as loaded at the start of the request.
    loaded_key: Option<String>,
    loaded_expires_at: u64,
    created_at: u64,
    data: Map<String, Value>,
    dirty: bool,
    /// The client sent a cookie we did not accept: clear it.
    clear_cookie: bool,
}

/// Handle to the current request's session. Clones share state.
#[derive(Clone, Debug, Default)]
pub struct Session {
    state: Arc<Mutex<State>>,
}

impl Session {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ensure_id(s: &mut State) {
        if s.id.is_none() {
            s.id = Some(random_token());
            s.created_at = now_unix();
        }
    }

    /// The session id, if a session exists. Secret: never log it.
    pub fn id(&self) -> Option<String> {
        self.lock().id.clone()
    }

    /// `true` if this request carries no stored session yet.
    pub fn is_new(&self) -> bool {
        self.lock().loaded_key.is_none()
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let s = self.lock();
        s.data
            .get(key)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
    }

    pub fn contains(&self, key: &str) -> bool {
        self.lock().data.contains_key(key)
    }

    /// Store a value. Creates the session if needed.
    pub fn insert<T: Serialize>(&self, key: &str, value: T) -> Result<(), ThulaniError> {
        let v = serde_json::to_value(value)
            .map_err(|e| ThulaniError::Internal(format!("session value: {e}")))?;
        let mut s = self.lock();
        Self::ensure_id(&mut s);
        s.data.insert(key.to_string(), v);
        let size = serde_json::to_vec(&s.data)
            .map(|b| b.len())
            .unwrap_or(usize::MAX);
        if size > MAX_SESSION_BYTES {
            s.data.remove(key);
            return Err(ThulaniError::Internal("session data too large".into()));
        }
        s.dirty = true;
        Ok(())
    }

    pub fn remove(&self, key: &str) -> Option<Value> {
        let mut s = self.lock();
        let v = s.data.remove(key);
        if v.is_some() {
            s.dirty = true;
        }
        v
    }

    /// Remove all data but keep the session id.
    pub fn clear(&self) {
        let mut s = self.lock();
        if !s.data.is_empty() {
            s.data.clear();
            s.dirty = true;
        }
    }

    /// New id, same data, fresh absolute lifetime; the old id stops
    /// working immediately. Call on login / privilege change.
    pub fn regenerate(&self) {
        let mut s = self.lock();
        s.id = Some(random_token());
        s.created_at = now_unix();
        s.dirty = true;
    }

    /// End the session: delete it server-side and clear the cookie.
    pub fn destroy(&self) {
        let mut s = self.lock();
        s.id = None;
        s.data.clear();
        s.dirty = false;
    }
}

/// Session cookie and lifetime settings.
#[derive(Debug, Clone)]
pub struct SessionConfig {
    pub cookie_name: String,
    pub secure: bool,
    pub same_site: SameSite,
    /// Inactivity limit; refreshed on use.
    pub idle_timeout: Duration,
    /// Hard limit from creation (or last `regenerate`).
    pub absolute_timeout: Duration,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            cookie_name: default_name("sid", true),
            secure: true,
            same_site: SameSite::Lax,
            idle_timeout: Duration::from_secs(2 * 3600),
            absolute_timeout: Duration::from_secs(7 * 24 * 3600),
        }
    }
}

/// Session middleware. Register it **before** `Csrf`.
#[derive(Clone)]
pub struct SessionLayer {
    store: Arc<dyn SessionStore>,
    cfg: SessionConfig,
}

impl SessionLayer {
    pub fn new<S: SessionStore>(store: S) -> Self {
        Self::from_arc(Arc::new(store))
    }

    pub fn from_arc(store: Arc<dyn SessionStore>) -> Self {
        Self {
            store,
            cfg: SessionConfig::default(),
        }
    }

    pub fn config(mut self, cfg: SessionConfig) -> Self {
        self.cfg = cfg;
        self
    }

    /// `false` only for plain-HTTP local development. Also switches the
    /// default cookie name from `__Host-sid` to `sid` (browsers reject
    /// `__Host-` cookies without `Secure`).
    pub fn secure(mut self, yes: bool) -> Self {
        if self.cfg.cookie_name == default_name("sid", self.cfg.secure) {
            self.cfg.cookie_name = default_name("sid", yes);
        }
        self.cfg.secure = yes;
        self
    }

    pub fn cookie_name(mut self, name: &str) -> Self {
        self.cfg.cookie_name = name.to_string();
        self
    }

    pub fn same_site(mut self, s: SameSite) -> Self {
        self.cfg.same_site = s;
        self
    }

    pub fn idle_timeout(mut self, d: Duration) -> Self {
        self.cfg.idle_timeout = d.max(Duration::from_secs(60));
        self
    }

    pub fn absolute_timeout(mut self, d: Duration) -> Self {
        self.cfg.absolute_timeout = d.max(Duration::from_secs(60));
        self
    }

    pub fn store(&self) -> Arc<dyn SessionStore> {
        Arc::clone(&self.store)
    }

    /// Background thread that purges expired rows every `every`.
    pub fn spawn_cleanup(&self, every: Duration) -> std::io::Result<JoinHandle<()>> {
        let store = self.store();
        std::thread::Builder::new()
            .name("fornthulani-session-gc".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(every);
                    if let Err(e) = store.delete_expired(now_unix()) {
                        eprintln!("[fornthulani-auth] session cleanup failed: {e}");
                    }
                }
            })
    }

    fn load(&self, req: &Request) -> Result<State, ThulaniError> {
        let mut st = State::default();
        let name = &self.cfg.cookie_name;
        let Some(id) = cookie(req, name) else {
            st.clear_cookie = !cookie_values(req, name).is_empty();
            return Ok(st);
        };
        if id.len() != 43 || !is_b64url(id) {
            st.clear_cookie = true;
            return Ok(st);
        }
        let key = sha256_hex(id.as_bytes());
        let now = now_unix();
        let rec = self
            .store
            .load(&key)
            .map_err(|e| ThulaniError::Internal(e.to_string()))?;
        match rec {
            Some(rec)
                if rec.expires_at > now
                    && now
                        < rec
                            .created_at
                            .saturating_add(self.cfg.absolute_timeout.as_secs()) =>
            {
                let data = match serde_json::from_str::<Map<String, Value>>(&rec.data) {
                    Ok(d) => d,
                    Err(e) => {
                        eprintln!("[fornthulani-auth] corrupt session data, discarding: {e}");
                        Map::new()
                    }
                };
                st.id = Some(id.to_string());
                st.loaded_key = Some(key);
                st.loaded_expires_at = rec.expires_at;
                st.created_at = rec.created_at;
                st.data = data;
            }
            Some(_) => {
                let _ = self.store.delete(&key);
                st.clear_cookie = true;
            }
            None => st.clear_cookie = true,
        }
        Ok(st)
    }

    fn persist(&self, s: &State, resp: &mut Response) -> Result<(), crate::session::StoreError> {
        let now = now_unix();
        let cur_key = s.id.as_ref().map(|id| sha256_hex(id.as_bytes()));

        if let Some(old) = &s.loaded_key
            && cur_key.as_ref() != Some(old)
        {
            self.store.delete(old)?;
        }

        match (&s.id, &cur_key) {
            (Some(id), Some(key)) => {
                let idle = self.cfg.idle_timeout.as_secs();
                let changed = s.loaded_key.as_ref() != Some(key);
                let touch = s.loaded_expires_at < now + idle / 2;
                if !(changed || s.dirty || touch) {
                    return Ok(());
                }
                let hard_end = s
                    .created_at
                    .saturating_add(self.cfg.absolute_timeout.as_secs());
                let expires_at = (now + idle).min(hard_end);
                let data = serde_json::to_string(&s.data).unwrap_or_else(|_| "{}".into());
                self.store.save(
                    key,
                    &SessionRecord {
                        data,
                        created_at: s.created_at,
                        expires_at,
                    },
                )?;
                let mut c = SetCookie::new(&self.cfg.cookie_name, id);
                c.max_age = Some(expires_at.saturating_sub(now) as i64);
                c.secure = self.cfg.secure;
                c.same_site = self.cfg.same_site;
                c.apply(resp);
                set_if_absent(resp, "Cache-Control", "no-store");
            }
            _ => {
                if s.loaded_key.is_some() || s.clear_cookie {
                    SetCookie::removal(&self.cfg.cookie_name, self.cfg.secure, self.cfg.same_site)
                        .apply(resp);
                    set_if_absent(resp, "Cache-Control", "no-store");
                }
            }
        }
        Ok(())
    }
}

impl Middleware for SessionLayer {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        let state = self.load(req)?;
        req.extensions.insert(Session {
            state: Arc::new(Mutex::new(state)),
        });
        Ok(None)
    }

    fn after(&self, req: &Request, resp: &mut Response) {
        let Some(session) = req.extensions.get::<Session>() else {
            return;
        };
        let s = session.lock();
        if let Err(e) = self.persist(&s, resp) {
            // The user believes they are logged in/out; if we could not
            // record it, say so instead of silently diverging.
            eprintln!("[fornthulani-auth] {e}");
            *resp = Response::text(Status::INTERNAL_SERVER_ERROR, "Internal Server Error");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer() -> (SessionLayer, Arc<MemoryStore>) {
        let store = Arc::new(MemoryStore::new());
        let l = SessionLayer::from_arc(store.clone() as Arc<dyn SessionStore>);
        (l, store)
    }

    fn req_with(cookie_hdr: Option<&str>) -> Request {
        let mut r = Request::new("GET", "/");
        if let Some(c) = cookie_hdr {
            r.headers.insert("cookie".into(), c.into());
        }
        r
    }

    /// Run before -> f -> after, return the response.
    fn cycle(l: &SessionLayer, mut r: Request, f: impl FnOnce(&Session)) -> Response {
        l.before(&mut r).unwrap();
        f(r.extensions.get::<Session>().unwrap());
        let mut resp = Response::text(Status::OK, "ok");
        l.after(&r, &mut resp);
        resp
    }

    fn set_cookie(resp: &Response) -> Option<String> {
        resp.get_header("Set-Cookie").map(str::to_string)
    }

    fn cookie_pair(resp: &Response) -> String {
        set_cookie(resp)
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    #[test]
    fn anonymous_costs_nothing() {
        let (l, store) = layer();
        let resp = cycle(&l, req_with(None), |_| {});
        assert!(set_cookie(&resp).is_none());
        assert!(store.is_empty());
    }

    #[test]
    fn create_read_and_hash_at_rest() {
        let (l, store) = layer();
        let resp = cycle(&l, req_with(None), |s| s.insert("uid", 7).unwrap());
        let sc = set_cookie(&resp).unwrap();
        assert!(sc.starts_with("__Host-sid="));
        assert!(sc.contains("HttpOnly") && sc.contains("Secure") && sc.contains("SameSite=Lax"));
        assert_eq!(resp.get_header("Cache-Control"), Some("no-store"));
        assert_eq!(store.len(), 1);

        let pair = cookie_pair(&resp);
        let id = pair.split_once('=').unwrap().1;
        assert!(store.load(id).unwrap().is_none(), "raw id is not the key");
        assert!(store.load(&sha256_hex(id.as_bytes())).unwrap().is_some());

        let mut seen = None;
        let resp2 = cycle(&l, req_with(Some(&pair)), |s| seen = s.get::<i64>("uid"));
        assert_eq!(seen, Some(7));
        assert!(
            set_cookie(&resp2).is_none(),
            "no write when unchanged and fresh"
        );
    }

    #[test]
    fn regenerate_kills_old_id() {
        let (l, store) = layer();
        let resp = cycle(&l, req_with(None), |s| s.insert("a", 1).unwrap());
        let old = cookie_pair(&resp);
        let resp = cycle(&l, req_with(Some(&old)), |s| s.regenerate());
        let new = cookie_pair(&resp);
        assert_ne!(old, new);
        assert_eq!(store.len(), 1);

        let mut v = None;
        cycle(&l, req_with(Some(&old)), |s| v = s.get::<i64>("a"));
        assert_eq!(v, None, "old id rejected");
        cycle(&l, req_with(Some(&new)), |s| v = s.get::<i64>("a"));
        assert_eq!(v, Some(1), "data carried over");
    }

    #[test]
    fn destroy_deletes_and_clears_cookie() {
        let (l, store) = layer();
        let resp = cycle(&l, req_with(None), |s| s.insert("a", 1).unwrap());
        let pair = cookie_pair(&resp);
        let resp = cycle(&l, req_with(Some(&pair)), |s| s.destroy());
        assert!(set_cookie(&resp).unwrap().contains("Max-Age=0"));
        assert!(store.is_empty());
    }

    #[test]
    fn junk_unknown_and_duplicate_cookies() {
        let (l, store) = layer();
        for c in [
            "__Host-sid=short",
            "__Host-sid=../../etc/passwd",
            &format!("__Host-sid={}", random_token()),
            "__Host-sid=a; __Host-sid=b",
        ] {
            let mut is_new = false;
            let resp = cycle(&l, req_with(Some(c)), |s| is_new = s.is_new());
            assert!(is_new, "{c}");
            assert!(set_cookie(&resp).unwrap().contains("Max-Age=0"), "{c}");
        }
        assert!(store.is_empty());
    }

    #[test]
    fn expired_sessions_are_refused_and_deleted() {
        let (l, store) = layer();
        let id = random_token();
        let key = sha256_hex(id.as_bytes());
        let now = now_unix();
        store
            .save(
                &key,
                &SessionRecord {
                    data: r#"{"a":1}"#.into(),
                    created_at: now - 10,
                    expires_at: now - 1,
                },
            )
            .unwrap();
        let mut v: Option<i64> = None;
        cycle(&l, req_with(Some(&format!("__Host-sid={id}"))), |s| {
            v = s.get("a")
        });
        assert_eq!(v, None);
        assert!(store.is_empty());

        // absolute timeout even though idle expiry is in the future
        store
            .save(
                &key,
                &SessionRecord {
                    data: "{}".into(),
                    created_at: now - 8 * 24 * 3600,
                    expires_at: now + 100,
                },
            )
            .unwrap();
        let mut is_new = false;
        cycle(&l, req_with(Some(&format!("__Host-sid={id}"))), |s| {
            is_new = s.is_new()
        });
        assert!(is_new);
    }

    #[test]
    fn idle_refresh_is_throttled() {
        let (l, store) = layer();
        let id = random_token();
        let key = sha256_hex(id.as_bytes());
        let now = now_unix();
        // 10 min left of a 2 h idle window: should be refreshed
        store
            .save(
                &key,
                &SessionRecord {
                    data: "{}".into(),
                    created_at: now,
                    expires_at: now + 600,
                },
            )
            .unwrap();
        let resp = cycle(&l, req_with(Some(&format!("__Host-sid={id}"))), |_| {});
        assert!(set_cookie(&resp).is_some());
        assert!(store.load(&key).unwrap().unwrap().expires_at >= now + 7000);
    }

    #[test]
    fn dev_mode_cookie_name() {
        let (l, _) = layer();
        let l = l.secure(false);
        let resp = cycle(&l, req_with(None), |s| s.insert("a", 1).unwrap());
        let sc = set_cookie(&resp).unwrap();
        assert!(sc.starts_with("sid=") && !sc.contains("Secure"));
    }

    #[test]
    fn size_cap() {
        let s = Session::default();
        assert!(s.insert("big", "x".repeat(MAX_SESSION_BYTES)).is_err());
        assert!(!s.contains("big"));
    }

    #[cfg(feature = "sqlite")]
    #[test]
    fn sqlite_store() {
        let st = SqliteStore::in_memory().unwrap();
        let rec = SessionRecord {
            data: "{}".into(),
            created_at: 1,
            expires_at: 100,
        };
        st.save("k", &rec).unwrap();
        assert_eq!(st.load("k").unwrap(), Some(rec.clone()));
        st.save(
            "k",
            &SessionRecord {
                expires_at: 200,
                ..rec
            },
        )
        .unwrap();
        assert_eq!(st.load("k").unwrap().unwrap().expires_at, 200);
        st.save(
            "old",
            &SessionRecord {
                data: "{}".into(),
                created_at: 1,
                expires_at: 5,
            },
        )
        .unwrap();
        assert_eq!(st.delete_expired(10).unwrap(), 1);
        st.delete("k").unwrap();
        assert!(st.load("k").unwrap().is_none());
    }
}
