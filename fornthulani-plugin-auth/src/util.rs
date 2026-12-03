//! Small security primitives shared by every module.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use fornthulani::{Request, Response, Status, ThulaniError};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;

pub(crate) type HmacSha256 = Hmac<Sha256>;

/// `N` bytes from the operating system CSPRNG.
///
/// Panics only if the OS RNG is unavailable, which is unrecoverable for a
/// security component anyway. The server turns the panic into a 500.
pub(crate) fn random_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    getrandom::getrandom(&mut buf).expect("OS random number generator unavailable");
    buf
}

/// 256-bit random token, base64url without padding (43 chars).
pub fn random_token() -> String {
    b64e(&random_bytes::<32>())
}

pub(crate) fn b64e(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Strict base64url decoding (no padding, canonical trailing bits).
pub(crate) fn b64d(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s).ok()
}

pub(crate) fn is_b64url(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Constant-time byte comparison. Length is not secret.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && bool::from(a.ct_eq(b))
}

pub(crate) fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

pub(crate) fn sha256_hex(data: &[u8]) -> String {
    hex(&sha256(data))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(H[(b >> 4) as usize] as char);
        s.push(H[(b & 0xf) as usize] as char);
    }
    s
}

pub(crate) fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

pub(crate) fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    for p in parts {
        mac.update(p);
    }
    mac.finalize().into_bytes().into()
}

/// Seconds since the Unix epoch.
pub(crate) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Methods that must not change state, so they need no CSRF token.
pub(crate) fn is_safe_method(m: &str) -> bool {
    matches!(
        m.to_ascii_uppercase().as_str(),
        "GET" | "HEAD" | "OPTIONS" | "TRACE"
    )
}

pub(crate) fn has_header(resp: &Response, name: &str) -> bool {
    resp.extra_headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case(name))
}

pub(crate) fn set_if_absent(resp: &mut Response, name: &str, value: &str) {
    if !has_header(resp, name) {
        resp.extra_headers
            .push((name.to_string(), value.to_string()));
    }
}

/// A `401` carrying `WWW-Authenticate`, travelling as a `ThulaniError`.
pub(crate) fn unauthorized(challenge: &str, message: &str) -> ThulaniError {
    ThulaniError::Response(Box::new(
        Response::text(Status::UNAUTHORIZED, message).header("WWW-Authenticate", challenge),
    ))
}

/// Typed value placed in extensions by a middleware, or a 500 that says
/// which middleware is missing (a wiring bug, not a client error).
pub(crate) fn require_ext<'a, T: Send + Sync + 'static>(
    req: &'a Request,
    what: &str,
) -> Result<&'a T, ThulaniError> {
    req.extensions
        .get::<T>()
        .ok_or_else(|| ThulaniError::Internal(format!("{what} is not installed on this route")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let b = [0u8, 1, 0xab, 0xff];
        assert_eq!(unhex(&hex(&b)).unwrap(), b);
        assert!(unhex("abc").is_none());
        assert!(unhex("zz").is_none());
    }

    #[test]
    fn tokens_are_unique_and_url_safe() {
        let a = random_token();
        let b = random_token();
        assert_ne!(a, b);
        assert_eq!(a.len(), 43);
        assert!(is_b64url(&a));
    }

    #[test]
    fn ct_eq_works() {
        assert!(ct_eq(b"abc", b"abc"));
        assert!(!ct_eq(b"abc", b"abd"));
        assert!(!ct_eq(b"abc", b"abcd"));
    }
}
