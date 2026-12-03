//! Stateless authentication with JSON Web Tokens (HS256 only).
//!
//! ```ignore
//! #[derive(Serialize, Deserialize, Clone)]
//! struct User { role: String }
//!
//! let jwt = Jwt::new(secret_32_bytes_or_more)?
//!     .issuer("bookmark-api")
//!     .audience("bookmark-web")
//!     .ttl(Duration::from_secs(15 * 60));
//!
//! // issuing (e.g. in a login controller)
//! let token = jwt.issue("user-42", User { role: "admin".into() })?;
//!
//! // verifying (middleware)
//! router.get("/me", me).with(JwtAuth::<User>::new(jwt.clone()));
//! fn me(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
//!     let claims = req.claims::<User>()?;   // &Claims<User>
//!     Ok(Response::json(Status::OK, &claims.sub))
//! }
//! ```
//!
//! # Why this cannot be tricked by `alg` confusion
//!
//! The verifier never lets the token choose the algorithm. The header must
//! say `"alg":"HS256"` exactly; `none`, `HS384`, `RS256`, `ES256`, ... are
//! all refused before any cryptography runs, and there is no code path that
//! interprets the key as a public key. Headers with `crit` are refused, and
//! `jku`/`jwk`/`x5u`/`kid` are never used to locate keys.
//!
//! # Other checks
//!
//! * signature verified with a constant-time MAC comparison, *before* the
//!   payload is parsed;
//! * strict base64url (no padding, canonical encoding), exactly 3 parts,
//!   bounded token size;
//! * `exp` required, `nbf` and `iat` enforced, with a small clock leeway;
//! * optional `iss` / `aud` pinning;
//! * secrets shorter than 32 bytes are refused (RFC 7518 §3.2);
//! * key rotation: sign with the newest key, verify against old ones too.

use crate::util::{HmacSha256, b64d, b64e, hmac_sha256, now_unix, random_token, unauthorized};
use fornthulani::{Middleware, Request, Response, ThulaniError};
use hmac::Mac;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::marker::PhantomData;
use std::sync::Arc;
use std::time::Duration;

const HEADER_JSON: &str = r#"{"alg":"HS256","typ":"JWT"}"#;
const MAX_TOKEN_LEN: usize = 8 * 1024;
const MIN_SECRET_LEN: usize = 32;

/// Why a token was refused. Mapped to a generic 401 on the wire; the
/// detail is for logs and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JwtError {
    Malformed,
    UnsupportedAlgorithm,
    BadSignature,
    Expired,
    NotYetValid,
    IssuedInFuture,
    WrongIssuer,
    WrongAudience,
    InvalidClaims,
}

impl std::fmt::Display for JwtError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            JwtError::Malformed => "malformed token",
            JwtError::UnsupportedAlgorithm => "unsupported algorithm",
            JwtError::BadSignature => "invalid signature",
            JwtError::Expired => "token expired",
            JwtError::NotYetValid => "token not yet valid",
            JwtError::IssuedInFuture => "token issued in the future",
            JwtError::WrongIssuer => "wrong issuer",
            JwtError::WrongAudience => "wrong audience",
            JwtError::InvalidClaims => "invalid claims",
        };
        f.write_str(s)
    }
}

impl std::error::Error for JwtError {}

impl From<JwtError> for ThulaniError {
    fn from(e: JwtError) -> Self {
        // Expiry is safe (and useful) to disclose: clients refresh on it.
        // Everything else is reported identically.
        let (desc, msg) = match e {
            JwtError::Expired => ("token expired", "token expired"),
            _ => ("invalid token", "invalid token"),
        };
        unauthorized(
            &format!("Bearer error=\"invalid_token\", error_description=\"{desc}\""),
            msg,
        )
    }
}

/// `aud` may be a string or an array of strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Audience {
    One(String),
    Many(Vec<String>),
}

impl Audience {
    pub fn contains(&self, aud: &str) -> bool {
        match self {
            Audience::One(a) => a == aud,
            Audience::Many(v) => v.iter().any(|a| a == aud),
        }
    }
}

/// No application data, only registered claims.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoClaims {}

/// Registered claims plus application data `T` (flattened into the payload).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Claims<T = NoClaims> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iss: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aud: Option<Audience>,
    /// Expiry, seconds since the epoch. Required.
    pub exp: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nbf: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iat: Option<u64>,
    /// Unique token id (useful for a revocation list).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jti: Option<String>,
    #[serde(flatten)]
    pub data: T,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    #[serde(default)]
    typ: Option<String>,
    #[serde(default)]
    crit: Option<serde_json::Value>,
}

struct Inner {
    /// `keys[0]` signs; all keys verify.
    keys: Vec<Vec<u8>>,
    issuer: Option<String>,
    audience: Option<String>,
    leeway: u64,
    ttl: u64,
}

/// HS256 signer/verifier. Cheap to clone.
#[derive(Clone)]
pub struct Jwt {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Jwt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Jwt")
            .field("keys", &self.inner.keys.len())
            .field("issuer", &self.inner.issuer)
            .field("audience", &self.inner.audience)
            .finish()
    }
}

fn check_secret(secret: &[u8]) -> Result<Vec<u8>, ThulaniError> {
    if secret.len() < MIN_SECRET_LEN {
        return Err(ThulaniError::Internal(format!(
            "JWT secret must be at least {MIN_SECRET_LEN} bytes"
        )));
    }
    Ok(secret.to_vec())
}

impl Jwt {
    /// `secret` must be >= 32 random bytes (e.g. from `openssl rand 32`).
    pub fn new(secret: &[u8]) -> Result<Self, ThulaniError> {
        Ok(Self {
            inner: Arc::new(Inner {
                keys: vec![check_secret(secret)?],
                issuer: None,
                audience: None,
                leeway: 30,
                ttl: 15 * 60,
            }),
        })
    }

    fn edit(mut self, f: impl FnOnce(&mut Inner)) -> Self {
        match Arc::get_mut(&mut self.inner) {
            Some(inner) => f(inner),
            None => panic!("configure Jwt before cloning it"),
        }
        self
    }

    /// Stamp `iss` on issued tokens and require it when verifying.
    pub fn issuer(self, iss: &str) -> Self {
        let iss = iss.to_string();
        self.edit(|i| i.issuer = Some(iss))
    }

    /// Stamp `aud` on issued tokens and require it when verifying.
    pub fn audience(self, aud: &str) -> Self {
        let aud = aud.to_string();
        self.edit(|i| i.audience = Some(aud))
    }

    /// Allowed clock skew for `exp`/`nbf`/`iat` (default 30 s, max 5 min).
    pub fn leeway(self, d: Duration) -> Self {
        let secs = d.as_secs().min(300);
        self.edit(|i| i.leeway = secs)
    }

    /// Lifetime of tokens from [`Jwt::issue`] (default 15 min).
    pub fn ttl(self, d: Duration) -> Self {
        let secs = d.as_secs().max(1);
        self.edit(|i| i.ttl = secs)
    }

    /// Accept tokens signed with a previous secret during rotation.
    pub fn previous_key(self, secret: &[u8]) -> Result<Self, ThulaniError> {
        let k = check_secret(secret)?;
        Ok(self.edit(|i| i.keys.push(k)))
    }

    /// Issue a token for `subject` with the configured ttl, iss, aud,
    /// a fresh `jti`, and `iat = nbf = now`.
    pub fn issue<T: Serialize>(&self, subject: &str, data: T) -> Result<String, ThulaniError> {
        let now = now_unix();
        self.encode(&Claims {
            sub: Some(subject.to_string()),
            iss: self.inner.issuer.clone(),
            aud: self.inner.audience.clone().map(Audience::One),
            exp: now + self.inner.ttl,
            nbf: Some(now),
            iat: Some(now),
            jti: Some(random_token()),
            data,
        })
    }

    /// Sign arbitrary claims.
    pub fn encode<T: Serialize>(&self, claims: &Claims<T>) -> Result<String, ThulaniError> {
        let payload = serde_json::to_vec(claims)
            .map_err(|e| ThulaniError::Internal(format!("jwt claims: {e}")))?;
        let signing_input = format!("{}.{}", b64e(HEADER_JSON.as_bytes()), b64e(&payload));
        let sig = hmac_sha256(&self.inner.keys[0], &[signing_input.as_bytes()]);
        Ok(format!("{signing_input}.{}", b64e(&sig)))
    }

    /// Verify a token and return its claims.
    pub fn decode<T: DeserializeOwned>(&self, token: &str) -> Result<Claims<T>, JwtError> {
        self.decode_at(token, now_unix())
    }

    fn decode_at<T: DeserializeOwned>(&self, token: &str, now: u64) -> Result<Claims<T>, JwtError> {
        if token.is_empty() || token.len() > MAX_TOKEN_LEN {
            return Err(JwtError::Malformed);
        }
        let mut parts = token.split('.');
        let (Some(h64), Some(p64), Some(s64), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(JwtError::Malformed);
        };

        // 1. header: algorithm pinned, before any crypto.
        let header: Header = b64d(h64)
            .and_then(|b| serde_json::from_slice(&b).ok())
            .ok_or(JwtError::Malformed)?;
        if header.alg != "HS256" {
            return Err(JwtError::UnsupportedAlgorithm);
        }
        if header.crit.is_some() {
            return Err(JwtError::UnsupportedAlgorithm);
        }
        if let Some(typ) = &header.typ
            && !typ.eq_ignore_ascii_case("JWT")
        {
            return Err(JwtError::Malformed);
        }

        // 2. signature (constant-time), still before parsing the payload.
        let sig = b64d(s64).ok_or(JwtError::Malformed)?;
        if sig.len() != 32 {
            return Err(JwtError::BadSignature);
        }
        let signing_input = &token[..h64.len() + 1 + p64.len()];
        let mut ok = false;
        for key in &self.inner.keys {
            let mut mac = HmacSha256::new_from_slice(key).expect("any key length");
            mac.update(signing_input.as_bytes());
            // No early exit, so timing does not reveal which key matched.
            ok |= mac.verify_slice(&sig).is_ok();
        }
        if !ok {
            return Err(JwtError::BadSignature);
        }

        // 3. claims.
        let payload = b64d(p64).ok_or(JwtError::Malformed)?;
        let claims: Claims<T> =
            serde_json::from_slice(&payload).map_err(|_| JwtError::InvalidClaims)?;

        let leeway = self.inner.leeway;
        if now > claims.exp.saturating_add(leeway) {
            return Err(JwtError::Expired);
        }
        if let Some(nbf) = claims.nbf
            && now.saturating_add(leeway) < nbf
        {
            return Err(JwtError::NotYetValid);
        }
        if let Some(iat) = claims.iat
            && iat > now.saturating_add(leeway)
        {
            return Err(JwtError::IssuedInFuture);
        }
        if let Some(want) = &self.inner.issuer
            && claims.iss.as_deref() != Some(want.as_str())
        {
            return Err(JwtError::WrongIssuer);
        }
        if let Some(want) = &self.inner.audience
            && !claims.aud.as_ref().is_some_and(|a| a.contains(want))
        {
            return Err(JwtError::WrongAudience);
        }
        Ok(claims)
    }
}

/// Middleware: verifies `Authorization: Bearer <jwt>` and stores
/// [`Claims<T>`] in the request extensions. Also exposes the [`Jwt`]
/// itself so controllers can issue/refresh tokens (`req.jwt()?`).
pub struct JwtAuth<T = NoClaims> {
    jwt: Jwt,
    optional: bool,
    _t: PhantomData<fn() -> T>,
}

impl<T> JwtAuth<T> {
    /// Rejects requests without a valid token (401).
    pub fn new(jwt: Jwt) -> Self {
        Self {
            jwt,
            optional: false,
            _t: PhantomData,
        }
    }

    /// Lets anonymous requests through (no claims attached), but still
    /// rejects a token that is *present* and invalid.
    pub fn optional(jwt: Jwt) -> Self {
        Self {
            jwt,
            optional: true,
            _t: PhantomData,
        }
    }
}

impl<T> Middleware for JwtAuth<T>
where
    T: DeserializeOwned + Send + Sync + 'static,
{
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        req.extensions.insert(self.jwt.clone());
        let token = match req.bearer_token() {
            Some(t) => t.to_string(),
            None if self.optional && req.header("authorization").is_none() => return Ok(None),
            None => {
                return Err(unauthorized("Bearer", "missing bearer token"));
            }
        };
        let claims: Claims<T> = self.jwt.decode(&token)?;
        req.extensions.insert(claims);
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fornthulani::Status;

    const K: &[u8] = b"0123456789abcdef0123456789abcdef";
    const K2: &[u8] = b"ffffffffffffffffffffffffffffffff";

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct User {
        role: String,
    }

    fn jwt() -> Jwt {
        Jwt::new(K).unwrap().issuer("me").audience("you")
    }

    fn forge(header: &str, payload: &str, key: &[u8]) -> String {
        let input = format!("{}.{}", b64e(header.as_bytes()), b64e(payload.as_bytes()));
        let sig = hmac_sha256(key, &[input.as_bytes()]);
        format!("{input}.{}", b64e(&sig))
    }

    #[test]
    fn roundtrip() {
        let j = jwt();
        let t = j
            .issue(
                "u1",
                User {
                    role: "admin".into(),
                },
            )
            .unwrap();
        let c: Claims<User> = j.decode(&t).unwrap();
        assert_eq!(c.sub.as_deref(), Some("u1"));
        assert_eq!(c.data.role, "admin");
        assert!(c.jti.is_some());
    }

    #[test]
    fn short_secret_refused() {
        assert!(Jwt::new(b"short").is_err());
    }

    #[test]
    fn alg_none_and_others_refused() {
        let j = jwt();
        let now = now_unix();
        let p = format!(r#"{{"exp":{},"iss":"me","aud":"you"}}"#, now + 60);
        for alg in [
            "none", "None", "HS384", "HS512", "RS256", "ES256", "hs256", "",
        ] {
            let h = format!(r#"{{"alg":"{alg}","typ":"JWT"}}"#);
            let t = forge(&h, &p, K);
            assert_eq!(
                j.decode::<NoClaims>(&t).unwrap_err(),
                JwtError::UnsupportedAlgorithm,
                "{alg}"
            );
        }
        // classic "alg":"none" with empty signature
        let t = format!("{}.{}.", b64e(br#"{"alg":"none"}"#), b64e(p.as_bytes()));
        assert!(j.decode::<NoClaims>(&t).is_err());
        // missing alg
        let t = forge(r#"{"typ":"JWT"}"#, &p, K);
        assert_eq!(j.decode::<NoClaims>(&t).unwrap_err(), JwtError::Malformed);
        // crit header
        let t = forge(r#"{"alg":"HS256","crit":["exp"]}"#, &p, K);
        assert!(j.decode::<NoClaims>(&t).is_err());
    }

    #[test]
    fn tampering_detected() {
        let j = jwt();
        let t = j
            .issue(
                "u1",
                User {
                    role: "user".into(),
                },
            )
            .unwrap();
        let parts: Vec<&str> = t.split('.').collect();
        let evil = b64e(
            format!(
                r#"{{"sub":"u1","role":"admin","exp":{},"iss":"me","aud":"you"}}"#,
                now_unix() + 999
            )
            .as_bytes(),
        );
        let forged = format!("{}.{}.{}", parts[0], evil, parts[2]);
        assert_eq!(
            j.decode::<User>(&forged).unwrap_err(),
            JwtError::BadSignature
        );
        let other = Jwt::new(K2).unwrap().issuer("me").audience("you");
        assert_eq!(
            other.decode::<User>(&t).unwrap_err(),
            JwtError::BadSignature
        );
    }

    #[test]
    fn time_claims() {
        let j = jwt();
        let now = 1_000_000;
        let mk = |exp: u64, nbf: Option<u64>, iat: Option<u64>| {
            j.encode(&Claims {
                sub: None,
                iss: Some("me".into()),
                aud: Some(Audience::One("you".into())),
                exp,
                nbf,
                iat,
                jti: None,
                data: NoClaims {},
            })
            .unwrap()
        };
        let d = |t: &str| j.decode_at::<NoClaims>(t, now);
        assert!(d(&mk(now + 10, None, None)).is_ok());
        assert!(d(&mk(now - 10, None, None)).is_ok(), "within leeway");
        assert_eq!(d(&mk(now - 31, None, None)).unwrap_err(), JwtError::Expired);
        assert_eq!(
            d(&mk(now + 100, Some(now + 100), None)).unwrap_err(),
            JwtError::NotYetValid
        );
        assert_eq!(
            d(&mk(now + 100, None, Some(now + 100))).unwrap_err(),
            JwtError::IssuedInFuture
        );
        // exp is mandatory
        let t = forge(r#"{"alg":"HS256"}"#, r#"{"iss":"me","aud":"you"}"#, K);
        assert_eq!(d(&t).unwrap_err(), JwtError::InvalidClaims);
    }

    #[test]
    fn iss_aud_enforced() {
        let j = jwt();
        let exp = now_unix() + 60;
        let t = forge(
            r#"{"alg":"HS256"}"#,
            &format!(r#"{{"exp":{exp},"iss":"evil","aud":"you"}}"#),
            K,
        );
        assert_eq!(j.decode::<NoClaims>(&t).unwrap_err(), JwtError::WrongIssuer);
        let t = forge(
            r#"{"alg":"HS256"}"#,
            &format!(r#"{{"exp":{exp},"iss":"me","aud":["x","you"]}}"#),
            K,
        );
        assert!(j.decode::<NoClaims>(&t).is_ok(), "aud array accepted");
        let t = forge(
            r#"{"alg":"HS256"}"#,
            &format!(r#"{{"exp":{exp},"iss":"me"}}"#),
            K,
        );
        assert_eq!(
            j.decode::<NoClaims>(&t).unwrap_err(),
            JwtError::WrongAudience
        );
    }

    #[test]
    fn structure_checks() {
        let j = jwt();
        for bad in ["", "a", "a.b", "a.b.c.d", "!!.@@.##", &"a".repeat(9000)] {
            assert!(j.decode::<NoClaims>(bad).is_err(), "{bad}");
        }
        // padded base64 is not canonical base64url
        let t = j.issue("u", NoClaims {}).unwrap();
        assert!(j.decode::<NoClaims>(&format!("{t}=")).is_err());
    }

    #[test]
    fn key_rotation() {
        let old = Jwt::new(K2).unwrap();
        let t = old.issue("u", NoClaims {}).unwrap();
        let new = Jwt::new(K).unwrap().previous_key(K2).unwrap();
        assert!(new.decode::<NoClaims>(&t).is_ok());
        assert!(Jwt::new(K).unwrap().decode::<NoClaims>(&t).is_err());
    }

    #[test]
    fn middleware() {
        let j = jwt();
        let mw = JwtAuth::<User>::new(j.clone());
        let t = j.issue("u9", User { role: "r".into() }).unwrap();

        let mut r = Request::new("GET", "/");
        r.headers
            .insert("authorization".into(), format!("Bearer {t}"));
        assert!(mw.before(&mut r).unwrap().is_none());
        assert_eq!(
            r.extensions.get::<Claims<User>>().unwrap().sub.as_deref(),
            Some("u9")
        );

        let mut r = Request::new("GET", "/");
        let resp = mw.before(&mut r).unwrap_err().into_response();
        assert_eq!(resp.status, Status::UNAUTHORIZED);

        let opt = JwtAuth::<User>::optional(j.clone());
        let mut r = Request::new("GET", "/");
        assert!(opt.before(&mut r).unwrap().is_none());
        assert!(r.extensions.get::<Claims<User>>().is_none());
        r.headers
            .insert("authorization".into(), "Bearer junk".into());
        assert!(
            opt.before(&mut r).is_err(),
            "present-but-bad is still refused"
        );
    }
}
