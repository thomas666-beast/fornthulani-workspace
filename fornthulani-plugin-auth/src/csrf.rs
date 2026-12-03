//! CSRF protection: signed double-submit cookie (OWASP recommended form).
//!
//! ```ignore
//! let server = Server::new(router)
//!     .with_middleware(SessionLayer::new(store))       // optional, but first
//!     .with_middleware(Csrf::new(csrf_secret)?);
//!
//! // HTML form:   <input type="hidden" name="_csrf" value="{{ req.csrf_token()? }}">
//! // JS / fetch:  headers: { "X-CSRF-Token": readCookie("__Host-csrf") }
//! ```
//!
//! # How it works
//!
//! Token = `nonce "." HMAC-SHA256(secret, "fth-csrf" | session-id | nonce)`.
//!
//! * Safe methods (GET/HEAD/OPTIONS/TRACE) get a token cookie if they do not
//!   already have a valid one. The cookie is readable by JS (not HttpOnly)
//!   so SPAs can echo it.
//! * Unsafe methods (POST/PUT/PATCH/DELETE/...) must send the same token
//!   back in `X-CSRF-Token` or in an `_csrf` form field. Cookie and
//!   submitted value are compared in constant time and the HMAC is checked.
//!
//! Why *signed*: a naive double-submit can be beaten by an attacker who can
//! write a cookie (a sibling subdomain, a MITM on plain HTTP). They cannot
//! forge the HMAC without the server secret, and because the token is
//! bound to the session id, a token minted for the attacker's own session
//! is useless in the victim's. The `__Host-` prefix additionally prevents
//! subdomains from setting the cookie at all.
//!
//! Defence in depth: requests whose `Sec-Fetch-Site` is `cross-site` are
//! refused outright on unsafe methods (modern browsers send it).
//!
//! When the session id changes (login/`regenerate`, logout/`destroy`) a
//! new token bound to the new id is issued automatically.
//!
//! Do not put this on bearer-token or API-key routes: CSRF only exists
//! where the browser attaches credentials automatically (cookies). Use
//! [`Csrf::exempt`] for such path prefixes.

use crate::cookie::{SameSite, SetCookie, cookie, default_name};
use crate::session::Session;
use crate::util::{b64d, b64e, ct_eq, hmac_sha256, is_safe_method, random_bytes};
use fornthulani::{Middleware, Request, Response, ThulaniError, parse_urlencoded};
use std::sync::Arc;

/// The token for this request, for embedding in forms / responses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsrfToken(pub String);

/// What `after` needs to know.
#[derive(Debug, Clone)]
struct CsrfState {
    binding: String,
    /// Set the cookie on the way out (new token minted in `before`).
    issue: bool,
}

struct Inner {
    secret: Vec<u8>,
    cookie_name: String,
    header: String,
    field: String,
    secure: bool,
    same_site: SameSite,
    exempt: Vec<String>,
    block_cross_site: bool,
}

/// CSRF middleware. Register **after** `SessionLayer` if you use sessions.
#[derive(Clone)]
pub struct Csrf {
    inner: Arc<Inner>,
}

impl Csrf {
    /// `secret` must be >= 32 random bytes, distinct from your JWT secret.
    pub fn new(secret: &[u8]) -> Result<Self, ThulaniError> {
        if secret.len() < 32 {
            return Err(ThulaniError::Internal(
                "CSRF secret must be at least 32 bytes".into(),
            ));
        }
        Ok(Self {
            inner: Arc::new(Inner {
                secret: secret.to_vec(),
                cookie_name: default_name("csrf", true),
                header: "x-csrf-token".into(),
                field: "_csrf".into(),
                secure: true,
                same_site: SameSite::Lax,
                exempt: Vec::new(),
                block_cross_site: true,
            }),
        })
    }

    fn edit(mut self, f: impl FnOnce(&mut Inner)) -> Self {
        f(Arc::get_mut(&mut self.inner).expect("configure Csrf before cloning it"));
        self
    }

    /// `false` only for plain-HTTP development (cookie becomes `csrf`).
    pub fn secure(self, yes: bool) -> Self {
        self.edit(|i| {
            if i.cookie_name == default_name("csrf", i.secure) {
                i.cookie_name = default_name("csrf", yes);
            }
            i.secure = yes;
        })
    }

    pub fn cookie_name(self, name: &str) -> Self {
        let n = name.to_string();
        self.edit(|i| i.cookie_name = n)
    }

    pub fn header_name(self, name: &str) -> Self {
        let n = name.to_ascii_lowercase();
        self.edit(|i| i.header = n)
    }

    pub fn form_field(self, name: &str) -> Self {
        let n = name.to_string();
        self.edit(|i| i.field = n)
    }

    pub fn same_site(self, s: SameSite) -> Self {
        self.edit(|i| i.same_site = s)
    }

    /// Skip CSRF checks for paths starting with `prefix` (e.g. `/api/`
    /// routes authenticated by bearer tokens, or webhooks).
    pub fn exempt(self, prefix: &str) -> Self {
        let p = prefix.to_string();
        self.edit(|i| i.exempt.push(p))
    }

    /// Refuse `Sec-Fetch-Site: cross-site` on unsafe methods (default on).
    pub fn block_cross_site(self, yes: bool) -> Self {
        self.edit(|i| i.block_cross_site = yes)
    }

    fn mac(&self, binding: &str, nonce: &[u8]) -> [u8; 32] {
        hmac_sha256(
            &self.inner.secret,
            &[b"fth-csrf\0", binding.as_bytes(), b"\0", nonce],
        )
    }

    /// Mint a token bound to `binding` (the session id, or "").
    pub fn mint(&self, binding: &str) -> String {
        let nonce = random_bytes::<32>();
        format!("{}.{}", b64e(&nonce), b64e(&self.mac(binding, &nonce)))
    }

    /// Is `token` a genuine token for `binding`?
    pub fn verify_token(&self, token: &str, binding: &str) -> bool {
        if token.len() > 200 {
            return false;
        }
        let Some((n, m)) = token.split_once('.') else {
            return false;
        };
        let (Some(nonce), Some(mac)) = (b64d(n), b64d(m)) else {
            return false;
        };
        nonce.len() == 32 && ct_eq(&mac, &self.mac(binding, &nonce))
    }

    fn binding(req: &Request) -> String {
        req.extensions
            .get::<Session>()
            .and_then(Session::id)
            .unwrap_or_default()
    }

    fn submitted(&self, req: &Request) -> Option<String> {
        if let Some(h) = req.header(&self.inner.header) {
            return Some(h.trim().to_string());
        }
        if req.media_type().as_deref() == Some("application/x-www-form-urlencoded") {
            let body = std::str::from_utf8(&req.body).ok()?;
            return parse_urlencoded(body)
                .into_iter()
                .find(|(k, _)| *k == self.inner.field)
                .map(|(_, v)| v);
        }
        None
    }

    fn set_cookie(&self, resp: &mut Response, token: &str) {
        let mut c = SetCookie::new(&self.inner.cookie_name, token);
        c.http_only = false; // JS must be able to read it to echo it
        c.secure = self.inner.secure;
        c.same_site = self.inner.same_site;
        c.apply(resp);
    }
}

fn forbidden() -> ThulaniError {
    ThulaniError::Forbidden("CSRF token missing or invalid".into())
}

impl Middleware for Csrf {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        if self
            .inner
            .exempt
            .iter()
            .any(|p| req.path.starts_with(p.as_str()))
        {
            return Ok(None);
        }
        let binding = Self::binding(req);
        let existing = cookie(req, &self.inner.cookie_name)
            .filter(|t| self.verify_token(t, &binding))
            .map(str::to_string);

        if is_safe_method(&req.method) {
            let (token, issue) = match existing {
                Some(t) => (t, false),
                None => (self.mint(&binding), true),
            };
            req.extensions.insert(CsrfToken(token));
            req.extensions.insert(CsrfState { binding, issue });
            return Ok(None);
        }

        if self.inner.block_cross_site
            && req
                .header("sec-fetch-site")
                .is_some_and(|v| v.eq_ignore_ascii_case("cross-site"))
        {
            return Err(forbidden());
        }

        let Some(cookie_token) = existing else {
            return Err(forbidden());
        };
        let Some(sent) = self.submitted(req) else {
            return Err(forbidden());
        };
        if !ct_eq(sent.as_bytes(), cookie_token.as_bytes()) {
            return Err(forbidden());
        }
        req.extensions.insert(CsrfToken(cookie_token));
        req.extensions.insert(CsrfState {
            binding,
            issue: false,
        });
        Ok(None)
    }

    fn after(&self, req: &Request, resp: &mut Response) {
        let Some(state) = req.extensions.get::<CsrfState>() else {
            return;
        };
        let now_binding = Self::binding(req);
        if now_binding != state.binding {
            // Session changed during this request (login/logout).
            let t = self.mint(&now_binding);
            self.set_cookie(resp, &t);
        } else if state.issue
            && let Some(CsrfToken(t)) = req.extensions.get::<CsrfToken>()
        {
            self.set_cookie(resp, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{MemoryStore, SessionLayer};
    use fornthulani::Status;

    const S: &[u8] = b"csrf-secret-csrf-secret-csrf-sec";

    fn csrf() -> Csrf {
        Csrf::new(S).unwrap()
    }

    fn token_from(resp: &Response) -> String {
        let sc = resp.get_header("Set-Cookie").unwrap();
        assert!(sc.starts_with("__Host-csrf=") && !sc.contains("HttpOnly"));
        sc.split(';')
            .next()
            .unwrap()
            .split_once('=')
            .unwrap()
            .1
            .to_string()
    }

    fn get(c: &Csrf, cookie_hdr: Option<&str>) -> (Request, Response) {
        let mut r = Request::new("GET", "/form");
        if let Some(h) = cookie_hdr {
            r.headers.insert("cookie".into(), h.into());
        }
        c.before(&mut r).unwrap();
        let mut resp = Response::text(Status::OK, "ok");
        c.after(&r, &mut resp);
        (r, resp)
    }

    fn post(
        c: &Csrf,
        cookie_tok: Option<&str>,
        header_tok: Option<&str>,
    ) -> Result<(), ThulaniError> {
        let mut r = Request::new("POST", "/form");
        if let Some(t) = cookie_tok {
            r.headers
                .insert("cookie".into(), format!("__Host-csrf={t}"));
        }
        if let Some(t) = header_tok {
            r.headers.insert("x-csrf-token".into(), t.into());
        }
        c.before(&mut r).map(|_| ())
    }

    #[test]
    fn get_issues_once() {
        let c = csrf();
        let (r, resp) = get(&c, None);
        let t = token_from(&resp);
        assert_eq!(r.extensions.get::<CsrfToken>().unwrap().0, t);
        let (_, resp2) = get(&c, Some(&format!("__Host-csrf={t}")));
        assert!(
            resp2.get_header("Set-Cookie").is_none(),
            "valid cookie kept"
        );
    }

    #[test]
    fn post_requires_matching_signed_token() {
        let c = csrf();
        let t = c.mint("");
        assert!(post(&c, Some(&t), Some(&t)).is_ok());
        assert_eq!(
            post(&c, None, None).unwrap_err().status(),
            Status::FORBIDDEN
        );
        assert!(post(&c, Some(&t), None).is_err(), "header missing");
        assert!(post(&c, None, Some(&t)).is_err(), "cookie missing");
        let other = c.mint("");
        assert!(post(&c, Some(&t), Some(&other)).is_err(), "mismatch");
        // attacker-planted, unsigned double-submit
        let fake = format!("{}.{}", b64e(&[1u8; 32]), b64e(&[2u8; 32]));
        assert!(
            post(&c, Some(&fake), Some(&fake)).is_err(),
            "forged signature"
        );
        // token from another server secret
        let foreign = Csrf::new(b"another-secret-another-secret-12")
            .unwrap()
            .mint("");
        assert!(post(&c, Some(&foreign), Some(&foreign)).is_err());
    }

    #[test]
    fn form_field_accepted() {
        let c = csrf();
        let t = c.mint("");
        let mut r = Request::new("POST", "/form");
        r.headers
            .insert("cookie".into(), format!("__Host-csrf={t}"));
        r.headers.insert(
            "content-type".into(),
            "application/x-www-form-urlencoded".into(),
        );
        r.body = format!("name=x&_csrf={t}").into_bytes();
        assert!(c.before(&mut r).is_ok());
    }

    #[test]
    fn cross_site_blocked_and_exempt_paths() {
        let c = csrf().exempt("/api/");
        let t = c.mint("");
        let mut r = Request::new("POST", "/form");
        r.headers
            .insert("cookie".into(), format!("__Host-csrf={t}"));
        r.headers.insert("x-csrf-token".into(), t.clone());
        r.headers
            .insert("sec-fetch-site".into(), "cross-site".into());
        assert!(c.before(&mut r).is_err());

        let mut r = Request::new("POST", "/api/items");
        assert!(c.before(&mut r).is_ok());
    }

    #[test]
    fn bound_to_session_and_rotated_on_login() {
        let sessions = SessionLayer::new(MemoryStore::new());
        let c = csrf();

        // A token minted for session A is useless in session B.
        let ta = c.mint("session-A");
        assert!(c.verify_token(&ta, "session-A"));
        assert!(!c.verify_token(&ta, "session-B"));
        assert!(!c.verify_token(&ta, ""));

        // Login regenerates the session -> a new bound token is issued.
        let mut r = Request::new("POST", "/login");
        let t0 = c.mint("");
        r.headers
            .insert("cookie".into(), format!("__Host-csrf={t0}"));
        r.headers.insert("x-csrf-token".into(), t0.clone());
        sessions.before(&mut r).unwrap();
        c.before(&mut r).unwrap();
        r.extensions.get::<Session>().unwrap().regenerate();
        let mut resp = Response::text(Status::OK, "ok");
        c.after(&r, &mut resp);
        sessions.after(&r, &mut resp);
        let new_tok = token_from(&resp);
        let sid = r.extensions.get::<Session>().unwrap().id().unwrap();
        assert!(c.verify_token(&new_tok, &sid));
        assert!(
            !c.verify_token(&t0, &sid),
            "pre-login token no longer valid"
        );
    }
}
