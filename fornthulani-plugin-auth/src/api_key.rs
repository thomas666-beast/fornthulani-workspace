//! API-key authentication.
//!
//! ```ignore
//! let keys = ApiKeys::new()
//!     .with_hash("billing-service", "9f86d0...")   // sha256 hex, from config
//!     .with_key("ci", &std::env::var("CI_API_KEY")?);
//! router.get("/internal/stats", stats).with(ApiKeyAuth::new(keys));
//!
//! fn stats(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
//!     let caller = req.api_key_id()?;            // "billing-service"
//!     ...
//! }
//! ```
//!
//! * Keys are kept only as SHA-256 digests. A leaked config or memory dump
//!   does not reveal usable keys. (Keys are 256-bit random, so a fast hash
//!   is sufficient; slow hashing is for low-entropy passwords.)
//! * Lookup compares the presented digest against **every** stored digest
//!   with a constant-time comparison and no early exit, so timing reveals
//!   neither the key nor which entry matched.
//! * Accepted from `X-API-Key: <key>` or, optionally,
//!   `Authorization: Bearer <key>`.

use crate::util::{ct_eq, random_token, sha256, unauthorized, unhex};
use fornthulani::{Middleware, Request, Response, ThulaniError};
use std::sync::Arc;
use subtle::{ConditionallySelectable, ConstantTimeEq};

/// Longest key accepted on the wire.
const MAX_KEY_LEN: usize = 256;

/// The identity attached to a request authenticated by API key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiKeyIdentity(pub String);

/// A set of valid keys, each with an identifier (a client/service name).
#[derive(Clone, Default)]
pub struct ApiKeys {
    entries: Vec<(String, [u8; 32])>,
}

impl ApiKeys {
    pub fn new() -> Self {
        Self::default()
    }

    /// Generate a new random key: `<prefix>_<43 base64url chars>`.
    /// Show it to the user once; store only [`ApiKeys::digest`] of it.
    pub fn generate(prefix: &str) -> String {
        format!("{prefix}_{}", random_token())
    }

    /// SHA-256 hex digest of a key, the form to persist.
    pub fn digest(key: &str) -> String {
        crate::util::hex(&sha256(key.as_bytes()))
    }

    /// Add a key from its plaintext (hashed immediately).
    pub fn with_key(mut self, id: &str, key: &str) -> Self {
        self.entries.push((id.to_string(), sha256(key.as_bytes())));
        self
    }

    /// Add a key from its stored SHA-256 hex digest.
    /// Panics on a malformed digest: that is a configuration bug.
    pub fn with_hash(mut self, id: &str, sha256_hex: &str) -> Self {
        let bytes = unhex(sha256_hex.trim())
            .filter(|b| b.len() == 32)
            .expect("API key digest must be 64 hex chars (sha256)");
        let mut d = [0u8; 32];
        d.copy_from_slice(&bytes);
        self.entries.push((id.to_string(), d));
        self
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The id of the matching key, if any. Constant-time over all entries.
    pub fn verify(&self, presented: &str) -> Option<&str> {
        if presented.is_empty() || presented.len() > MAX_KEY_LEN {
            return None;
        }
        let digest = sha256(presented.as_bytes());
        let mut found = subtle::Choice::from(0u8);
        let mut index = 0u32;
        for (i, (_, stored)) in self.entries.iter().enumerate() {
            let hit = stored.ct_eq(&digest);
            index = u32::conditional_select(&index, &(i as u32), hit & !found);
            found |= hit;
        }
        if bool::from(found) {
            self.entries.get(index as usize).map(|(id, _)| id.as_str())
        } else {
            None
        }
    }
}

/// Middleware: rejects requests without a valid key (401).
#[derive(Clone)]
pub struct ApiKeyAuth {
    keys: Arc<ApiKeys>,
    header: String,
    allow_bearer: bool,
}

impl ApiKeyAuth {
    pub fn new(keys: ApiKeys) -> Self {
        if keys.is_empty() {
            eprintln!(
                "[fornthulani-auth] ApiKeyAuth configured with no keys: every request will be refused"
            );
        }
        Self {
            keys: Arc::new(keys),
            header: "x-api-key".into(),
            allow_bearer: false,
        }
    }

    /// Read the key from a different header (default `X-API-Key`).
    pub fn header(mut self, name: &str) -> Self {
        self.header = name.to_ascii_lowercase();
        self
    }

    /// Also accept `Authorization: Bearer <key>`.
    pub fn allow_bearer(mut self, yes: bool) -> Self {
        self.allow_bearer = yes;
        self
    }

    fn presented<'a>(&self, req: &'a Request) -> Option<&'a str> {
        req.header(&self.header)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| self.allow_bearer.then(|| req.bearer_token()).flatten())
    }
}

impl Middleware for ApiKeyAuth {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        let Some(key) = self.presented(req) else {
            return Err(unauthorized("ApiKey", "missing API key"));
        };
        match self.keys.verify(key) {
            Some(id) => {
                req.extensions.insert(ApiKeyIdentity(id.to_string()));
                Ok(None)
            }
            None => Err(unauthorized("ApiKey", "invalid API key")),
        }
    }
}

/// Compare a presented secret with an expected one in constant time.
/// Convenience for one-off shared secrets (webhook tokens, ...).
pub fn secret_eq(presented: &str, expected: &str) -> bool {
    // Hash first so the comparison is fixed-length: lengths stay private.
    ct_eq(&sha256(presented.as_bytes()), &sha256(expected.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fornthulani::Status;

    fn keys() -> ApiKeys {
        ApiKeys::new()
            .with_key("alpha", "key-alpha")
            .with_hash("beta", &ApiKeys::digest("key-beta"))
    }

    #[test]
    fn verifies_and_identifies() {
        let k = keys();
        assert_eq!(k.verify("key-alpha"), Some("alpha"));
        assert_eq!(k.verify("key-beta"), Some("beta"));
        assert_eq!(k.verify("key-gamma"), None);
        assert_eq!(k.verify(""), None);
        assert_eq!(k.verify(&"x".repeat(1000)), None);
    }

    #[test]
    fn generated_keys_have_prefix() {
        let a = ApiKeys::generate("fth_live");
        assert!(a.starts_with("fth_live_"));
        assert_eq!(a.len(), "fth_live_".len() + 43);
    }

    #[test]
    fn middleware_header_and_bearer() {
        let mw = ApiKeyAuth::new(keys());
        let mut r = Request::new("GET", "/");
        r.headers.insert("x-api-key".into(), "key-alpha".into());
        assert!(mw.before(&mut r).unwrap().is_none());
        assert_eq!(r.extensions.get::<ApiKeyIdentity>().unwrap().0, "alpha");

        let mut r = Request::new("GET", "/");
        r.headers
            .insert("authorization".into(), "Bearer key-beta".into());
        let err = mw.before(&mut r).unwrap_err();
        assert_eq!(err.status(), Status::UNAUTHORIZED);

        let mw = mw.allow_bearer(true);
        assert!(mw.before(&mut r).unwrap().is_none());

        let mut r = Request::new("GET", "/");
        r.headers.insert("x-api-key".into(), "nope".into());
        let resp = mw.before(&mut r).unwrap_err().into_response();
        assert_eq!(resp.status, Status::UNAUTHORIZED);
        assert_eq!(resp.get_header("WWW-Authenticate"), Some("ApiKey"));
    }

    #[test]
    fn secret_eq_works() {
        assert!(secret_eq("a", "a"));
        assert!(!secret_eq("a", "b"));
        assert!(!secret_eq("a", "aa"));
    }
}
