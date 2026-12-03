//! Minimal, strict cookie reading and `Set-Cookie` building.
//!
//! The framework has no cookie API, so this module provides exactly what
//! the session and CSRF layers need. Values written here are always
//! base64url/hex, so no quoting or escaping is ever required.

use fornthulani::{Request, Response};

/// `SameSite` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameSite {
    Strict,
    Lax,
    None,
}

impl SameSite {
    fn as_str(self) -> &'static str {
        match self {
            SameSite::Strict => "Strict",
            SameSite::Lax => "Lax",
            SameSite::None => "None",
        }
    }
}

/// Every value of the cookie `name` sent by the client, in order.
///
/// Browsers can send the same name more than once (different paths or a
/// cookie planted by a sibling subdomain). Callers that make security
/// decisions should treat more than one value as suspicious; the
/// `__Host-` prefix used by default makes planting impossible.
pub fn cookie_values<'a>(req: &'a Request, name: &str) -> Vec<&'a str> {
    let Some(h) = req.header("cookie") else {
        return Vec::new();
    };
    h.split(';')
        .filter_map(|pair| {
            let (k, v) = pair.trim().split_once('=')?;
            (k.trim() == name).then(|| v.trim().trim_matches('"'))
        })
        .collect()
}

/// The single value of cookie `name`. `None` if absent **or duplicated**.
pub fn cookie<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    let v = cookie_values(req, name);
    if v.len() == 1 { Some(v[0]) } else { None }
}

/// Builder for one `Set-Cookie` header.
#[derive(Debug, Clone)]
pub struct SetCookie {
    pub name: String,
    pub value: String,
    pub max_age: Option<i64>,
    pub path: String,
    pub http_only: bool,
    pub secure: bool,
    pub same_site: SameSite,
}

impl SetCookie {
    pub fn new(name: &str, value: &str) -> Self {
        Self {
            name: name.to_string(),
            value: value.to_string(),
            max_age: None,
            path: "/".into(),
            http_only: true,
            secure: true,
            same_site: SameSite::Lax,
        }
    }

    /// A header that deletes the cookie.
    pub fn removal(name: &str, secure: bool, same_site: SameSite) -> Self {
        Self {
            max_age: Some(0),
            secure,
            same_site,
            ..Self::new(name, "")
        }
    }

    pub fn render(&self) -> String {
        let mut s = format!("{}={}; Path={}", self.name, self.value, self.path);
        if let Some(age) = self.max_age {
            s.push_str(&format!("; Max-Age={age}"));
        }
        if self.http_only {
            s.push_str("; HttpOnly");
        }
        // SameSite=None is rejected by browsers without Secure.
        if self.secure || self.same_site == SameSite::None {
            s.push_str("; Secure");
        }
        s.push_str("; SameSite=");
        s.push_str(self.same_site.as_str());
        s
    }

    /// Append to the response. Multiple cookies produce multiple headers.
    pub fn apply(&self, resp: &mut Response) {
        resp.extra_headers
            .push(("Set-Cookie".to_string(), self.render()));
    }
}

/// `__Host-<base>` when `secure`, else `<base>`. The `__Host-` prefix
/// forces Secure + Path=/ + no Domain, so subdomains cannot overwrite it.
pub(crate) fn default_name(base: &str, secure: bool) -> String {
    if secure {
        format!("__Host-{base}")
    } else {
        base.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cookies() {
        let mut r = Request::new("GET", "/");
        r.headers
            .insert("cookie".into(), "a=1; b=two ; c=\"q\"; a2=x".into());
        assert_eq!(cookie(&r, "a"), Some("1"));
        assert_eq!(cookie(&r, "b"), Some("two"));
        assert_eq!(cookie(&r, "c"), Some("q"));
        assert_eq!(cookie(&r, "zz"), None);
    }

    #[test]
    fn duplicates_are_refused() {
        let mut r = Request::new("GET", "/");
        r.headers.insert("cookie".into(), "sid=a; sid=b".into());
        assert_eq!(cookie(&r, "sid"), None);
        assert_eq!(cookie_values(&r, "sid"), vec!["a", "b"]);
    }

    #[test]
    fn renders_secure_defaults() {
        let s = SetCookie::new("__Host-sid", "v").render();
        assert_eq!(s, "__Host-sid=v; Path=/; HttpOnly; Secure; SameSite=Lax");
        let d = SetCookie::removal("x", false, SameSite::Strict).render();
        assert!(d.contains("Max-Age=0") && !d.contains("Secure"));
    }
}
