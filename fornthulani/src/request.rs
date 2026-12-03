//! HTTP/1.x request parsing.
//!
//! This parser is intentionally strict. Anything ambiguous is rejected
//! rather than "interpreted", because ambiguity between this server and a
//! reverse proxy in front of it is what request-smuggling attacks exploit.
//!
//! Enforced here:
//!   * size limits on request line, header section, header count and body
//!     (the body limit is checked against `Content-Length` *before* any
//!     allocation);
//!   * a hard total deadline for the head and for the body (slowloris);
//!   * CRLF-only line endings, no obsolete line folding, valid header
//!     names/values (no control characters);
//!   * `Content-Length` must be a plain decimal, may appear once, and may
//!     not be combined with `Transfer-Encoding` (which is not supported: 501);
//!   * exactly one `Host` on HTTP/1.1;
//!   * the request target is canonicalised once, here, so middleware and the
//!     router see the same path: percent-decoded per segment, empty segments
//!     collapsed, `.`/`..` segments and encoded slashes/backslashes/control
//!     characters rejected.

use crate::config::ServerConfig;
use crate::response::Response;
use crate::status::Status;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------
// errors
// ---------------------------------------------------------------------

/// Why a request could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    BadRequest(&'static str),
    UriTooLong,
    HeaderTooLarge,
    BodyTooLarge,
    ExpectationFailed,
    NotImplemented(&'static str),
    VersionNotSupported,
    Timeout,
    /// The peer went away. Nothing to answer.
    Closed,
}

impl ParseError {
    pub fn status(&self) -> Option<Status> {
        Some(match self {
            ParseError::BadRequest(_) => Status::BAD_REQUEST,
            ParseError::UriTooLong => Status::URI_TOO_LONG,
            ParseError::HeaderTooLarge => Status::HEADER_FIELDS_TOO_LARGE,
            ParseError::BodyTooLarge => Status::PAYLOAD_TOO_LARGE,
            ParseError::ExpectationFailed => Status::EXPECTATION_FAILED,
            ParseError::NotImplemented(_) => Status::NOT_IMPLEMENTED,
            ParseError::VersionNotSupported => Status::VERSION_NOT_SUPPORTED,
            ParseError::Timeout => Status::REQUEST_TIMEOUT,
            ParseError::Closed => return None,
        })
    }

    /// The response to send, or `None` if the peer is already gone.
    pub fn into_response(self) -> Option<Response> {
        let status = self.status()?;
        let msg = match &self {
            ParseError::BadRequest(m) => format!("bad request: {m}"),
            ParseError::NotImplemented(m) => format!("not implemented: {m}"),
            _ => status.reason().to_string(),
        };
        Some(Response::text(status, &msg))
    }
}

fn from_io(e: io::Error) -> ParseError {
    match e.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => ParseError::Timeout,
        _ => ParseError::Closed,
    }
}

// ---------------------------------------------------------------------
// per-request typed storage
// ---------------------------------------------------------------------

/// Typed per-request storage, for middleware to hand data to controllers
/// (the authenticated user, a database transaction, ...).
#[derive(Default)]
pub struct Extensions(HashMap<TypeId, Box<dyn Any + Send + Sync>>);

impl Extensions {
    pub fn insert<T: Any + Send + Sync>(&mut self, value: T) {
        self.0.insert(TypeId::of::<T>(), Box::new(value));
    }

    pub fn get<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.0
            .get(&TypeId::of::<T>())
            .and_then(|b| b.downcast_ref::<T>())
    }
}

impl std::fmt::Debug for Extensions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Extensions({} items)", self.0.len())
    }
}

// ---------------------------------------------------------------------
// Request
// ---------------------------------------------------------------------

#[derive(Debug)]
pub struct Request {
    pub method: String,
    /// Canonical, percent-decoded path (see module docs). Never contains
    /// `.`/`..` segments, empty segments, or a trailing slash (except `/`).
    pub path: String,
    /// Raw (still percent-encoded) query string, without the `?`.
    pub query_string: String,
    /// Header names are lower-cased. Repeated headers are joined with `, `
    /// (`; ` for `cookie`).
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub remote_addr: Option<SocketAddr>,
    /// Request id: taken from a well-formed `X-Request-Id` header, otherwise
    /// generated. Echoed on the response. Not a secret.
    pub id: String,
    pub extensions: Extensions,
}

impl Request {
    /// Build a request by hand (tests, internal dispatch).
    /// A `?query` suffix on `path` is split off.
    pub fn new(method: &str, path: &str) -> Self {
        let (p, q) = match path.split_once('?') {
            Some((p, q)) => (p, q),
            None => (path, ""),
        };
        Request {
            method: method.to_string(),
            path: p.to_string(),
            query_string: q.to_string(),
            headers: HashMap::new(),
            body: Vec::new(),
            remote_addr: None,
            id: new_request_id(),
            extensions: Extensions::default(),
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    pub fn content_type(&self) -> Option<&str> {
        self.header("content-type")
    }

    /// The media type of `Content-Type`, lower-cased, without parameters:
    /// `Application/JSON; charset=utf-8` -> `application/json`.
    pub fn media_type(&self) -> Option<String> {
        self.content_type().map(|ct| {
            ct.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
        })
    }

    /// `Authorization: Bearer <token>` -> `<token>`.
    pub fn bearer_token(&self) -> Option<&str> {
        let v = self.header("authorization")?;
        let (scheme, token) = v.split_once(' ')?;
        if scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty() {
            Some(token.trim())
        } else {
            None
        }
    }

    /// Decoded query parameters, in order of appearance.
    pub fn query(&self) -> Vec<(String, String)> {
        parse_urlencoded(&self.query_string)
    }

    /// First value of a query parameter.
    pub fn query_param(&self, name: &str) -> Option<String> {
        self.query()
            .into_iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }

    /// Read and validate one request from `stream`.
    pub fn from_stream(stream: &TcpStream, cfg: &ServerConfig) -> Result<Self, ParseError> {
        let remote_addr = stream.peer_addr().ok();
        let mut reader = BufReader::new(Deadline::new(stream, cfg.header_timeout));

        let head = parse_head(&mut reader, cfg)?;

        if head.expect_continue && head.content_length > 0 {
            let mut w: &TcpStream = stream;
            w.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
                .map_err(from_io)?;
        }

        reader.get_mut().reset(cfg.body_timeout);
        let body = read_body(&mut reader, head.content_length)?;

        let id = match head.headers.get("x-request-id") {
            Some(v) if is_safe_request_id(v) => v.clone(),
            _ => new_request_id(),
        };

        Ok(Request {
            method: head.method,
            path: head.path,
            query_string: head.query,
            headers: head.headers,
            body,
            remote_addr,
            id,
            extensions: Extensions::default(),
        })
    }
}

// ---------------------------------------------------------------------
// deadline-enforcing reader
// ---------------------------------------------------------------------

/// A reader that fails with `TimedOut` once a *total* deadline passes.
/// A per-read socket timeout alone is not enough: an attacker who sends
/// one byte every few seconds never trips it.
struct Deadline<'a> {
    stream: &'a TcpStream,
    deadline: Instant,
}

impl<'a> Deadline<'a> {
    fn new(stream: &'a TcpStream, within: Duration) -> Self {
        Self {
            stream,
            deadline: Instant::now() + within,
        }
    }

    fn reset(&mut self, within: Duration) {
        self.deadline = Instant::now() + within;
    }
}

impl Read for Deadline<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = match self.deadline.checked_duration_since(Instant::now()) {
            Some(d) if !d.is_zero() => d,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "request deadline exceeded",
                ));
            }
        };
        self.stream.set_read_timeout(Some(left))?;
        let mut s = self.stream;
        s.read(buf)
    }
}

// ---------------------------------------------------------------------
// head parsing (generic over BufRead so it is unit-testable)
// ---------------------------------------------------------------------

pub(crate) struct Head {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: HashMap<String, String>,
    pub content_length: usize,
    pub expect_continue: bool,
}

/// Read one CRLF-terminated line of at most `max` bytes (terminator
/// included) without ever buffering more than that. Returns the line
/// without its CRLF, or `None` on a clean EOF before any byte.
fn read_line<R: BufRead>(
    r: &mut R,
    max: usize,
    too_long: ParseError,
) -> Result<Option<Vec<u8>>, ParseError> {
    let mut out: Vec<u8> = Vec::new();
    loop {
        let buf = r.fill_buf().map_err(from_io)?;
        if buf.is_empty() {
            return if out.is_empty() {
                Ok(None)
            } else {
                Err(ParseError::Closed)
            };
        }
        match buf.iter().position(|&b| b == b'\n') {
            Some(i) => {
                if out.len() + i + 1 > max {
                    return Err(too_long);
                }
                out.extend_from_slice(&buf[..i]);
                r.consume(i + 1);
                if out.last() != Some(&b'\r') {
                    return Err(ParseError::BadRequest("lines must end with CRLF"));
                }
                out.pop();
                return Ok(Some(out));
            }
            None => {
                if out.len() + buf.len() > max {
                    return Err(too_long);
                }
                let n = buf.len();
                out.extend_from_slice(buf);
                r.consume(n);
            }
        }
    }
}

pub(crate) fn parse_head<R: BufRead>(r: &mut R, cfg: &ServerConfig) -> Result<Head, ParseError> {
    // ---- request line ----
    let raw =
        read_line(r, cfg.max_request_line, ParseError::UriTooLong)?.ok_or(ParseError::Closed)?;
    let line = std::str::from_utf8(&raw)
        .map_err(|_| ParseError::BadRequest("request line is not valid text"))?;

    let mut it = line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (it.next(), it.next(), it.next(), it.next())
    else {
        return Err(ParseError::BadRequest("malformed request line"));
    };
    if !is_token(method) || method.len() > 16 {
        return Err(ParseError::BadRequest("invalid method"));
    }
    let http11 = match version {
        "HTTP/1.1" => true,
        "HTTP/1.0" => false,
        v if v.starts_with("HTTP/") => return Err(ParseError::VersionNotSupported),
        _ => return Err(ParseError::BadRequest("malformed HTTP version")),
    };
    let (path, query) = parse_target(target)?;

    // ---- headers ----
    let mut total = raw.len() + 2;
    let mut headers: HashMap<String, String> = HashMap::new();
    let mut count = 0usize;
    let mut host_seen = false;
    let mut content_length: Option<usize> = None;
    let mut has_te = false;
    let mut expect_continue = false;

    loop {
        let budget = cfg.max_header_bytes.saturating_sub(total);
        let l = read_line(r, budget, ParseError::HeaderTooLarge)?.ok_or(ParseError::Closed)?;
        total += l.len() + 2;
        if l.is_empty() {
            break;
        }
        count += 1;
        if count > cfg.max_headers {
            return Err(ParseError::HeaderTooLarge);
        }

        let text = std::str::from_utf8(&l)
            .map_err(|_| ParseError::BadRequest("header is not valid text"))?;
        if text.starts_with(' ') || text.starts_with('\t') {
            return Err(ParseError::BadRequest(
                "obsolete line folding is not allowed",
            ));
        }
        let (name, value) = text
            .split_once(':')
            .ok_or(ParseError::BadRequest("malformed header"))?;
        if !is_token(name) {
            return Err(ParseError::BadRequest("invalid header name"));
        }
        let value = value.trim_matches(|c: char| c == ' ' || c == '\t');
        if value.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7f) {
            return Err(ParseError::BadRequest("invalid character in header value"));
        }
        let name = name.to_ascii_lowercase();

        match name.as_str() {
            "content-length" => {
                if content_length.is_some() {
                    return Err(ParseError::BadRequest("duplicate content-length"));
                }
                if value.is_empty()
                    || value.len() > 18
                    || !value.bytes().all(|b| b.is_ascii_digit())
                {
                    return Err(ParseError::BadRequest("invalid content-length"));
                }
                let n: u64 = value
                    .parse()
                    .map_err(|_| ParseError::BadRequest("invalid content-length"))?;
                if n > cfg.max_body_bytes as u64 {
                    return Err(ParseError::BodyTooLarge);
                }
                content_length = Some(n as usize);
            }
            "transfer-encoding" => has_te = true,
            "host" => {
                if host_seen {
                    return Err(ParseError::BadRequest("duplicate host"));
                }
                host_seen = true;
            }
            "expect" => {
                if value.eq_ignore_ascii_case("100-continue") {
                    expect_continue = true;
                } else {
                    return Err(ParseError::ExpectationFailed);
                }
            }
            _ => {}
        }

        match headers.get_mut(&name) {
            Some(existing) => {
                existing.push_str(if name == "cookie" { "; " } else { ", " });
                existing.push_str(value);
            }
            None => {
                headers.insert(name, value.to_string());
            }
        }
    }

    if has_te {
        if content_length.is_some() {
            return Err(ParseError::BadRequest(
                "content-length and transfer-encoding together",
            ));
        }
        return Err(ParseError::NotImplemented("transfer-encoding"));
    }
    if http11 && !host_seen {
        return Err(ParseError::BadRequest("missing host header"));
    }

    Ok(Head {
        method: method.to_string(),
        path,
        query,
        headers,
        content_length: content_length.unwrap_or(0),
        expect_continue,
    })
}

pub(crate) fn read_body<R: Read>(r: &mut R, len: usize) -> Result<Vec<u8>, ParseError> {
    if len == 0 {
        return Ok(Vec::new());
    }
    // Never pre-allocate the full declared length: grow as data arrives.
    let mut buf = Vec::with_capacity(len.min(64 * 1024));
    let n = r
        .by_ref()
        .take(len as u64)
        .read_to_end(&mut buf)
        .map_err(from_io)?;
    if n != len {
        return Err(ParseError::BadRequest("body shorter than content-length"));
    }
    Ok(buf)
}

// ---------------------------------------------------------------------
// target / encoding helpers
// ---------------------------------------------------------------------

fn parse_target(target: &str) -> Result<(String, String), ParseError> {
    if !target.starts_with('/') {
        return Err(ParseError::BadRequest("request target must start with /"));
    }
    if !target.bytes().all(|b| (0x21..=0x7e).contains(&b)) || target.contains('#') {
        return Err(ParseError::BadRequest(
            "invalid character in request target",
        ));
    }
    let (raw_path, query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target, ""),
    };

    let mut segments: Vec<String> = Vec::new();
    for seg in raw_path.split('/') {
        if seg.is_empty() {
            continue;
        }
        let decoded = percent_decode(seg, false)
            .ok_or(ParseError::BadRequest("invalid percent-encoding in path"))?;
        if decoded == "."
            || decoded == ".."
            || decoded.contains(['/', '\\'])
            || decoded.chars().any(|c| c.is_control())
        {
            return Err(ParseError::BadRequest("illegal path segment"));
        }
        segments.push(decoded);
    }
    let path = if segments.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", segments.join("/"))
    };
    Ok((path, query.to_string()))
}

/// RFC 7230 `token`.
pub(crate) fn is_token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().all(|b| {
            matches!(b,
                b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.'
                | b'^' | b'_' | b'`' | b'|' | b'~'
                | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z')
        })
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Strict percent-decoding. `None` on a malformed escape or invalid UTF-8.
pub fn percent_decode(s: &str, plus_as_space: bool) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                if i + 2 >= b.len() {
                    return None;
                }
                let hi = hex_val(b[i + 1])?;
                let lo = hex_val(b[i + 2])?;
                out.push((hi << 4) | lo);
                i += 3;
            }
            b'+' if plus_as_space => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Parse `a=1&b=two%20words` (query strings and
/// `application/x-www-form-urlencoded` bodies). Malformed escapes are kept
/// literally rather than rejected.
pub fn parse_urlencoded(s: &str) -> Vec<(String, String)> {
    s.split('&')
        .filter(|p| !p.is_empty())
        .map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            (
                percent_decode(k, true).unwrap_or_else(|| k.to_string()),
                percent_decode(v, true).unwrap_or_else(|| v.to_string()),
            )
        })
        .collect()
}

fn is_safe_request_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

/// 32 hex chars. Unique enough for log correlation; **not** a secret.
fn new_request_id() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);

    let mut a = RandomState::new().build_hasher();
    a.write_u128(nanos);
    a.write_u64(n);
    let mut b = RandomState::new().build_hasher();
    b.write_u64(n);
    b.write_u128(nanos);
    format!("{:016x}{:016x}", a.finish(), b.finish())
}

// ---------------------------------------------------------------------
// tests
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> ServerConfig {
        ServerConfig::default()
    }

    fn head(raw: &str) -> Result<Head, ParseError> {
        let mut r = raw.as_bytes();
        parse_head(&mut r, &cfg())
    }

    #[test]
    fn parses_simple_get() {
        let h = head("GET /a/b?x=1 HTTP/1.1\r\nHost: x\r\nFoo:  bar \r\n\r\n").unwrap();
        assert_eq!(h.method, "GET");
        assert_eq!(h.path, "/a/b");
        assert_eq!(h.query, "x=1");
        assert_eq!(h.headers["foo"], "bar");
        assert_eq!(h.content_length, 0);
    }

    #[test]
    fn canonicalises_path() {
        let h = head("GET //a///b/ HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(h.path, "/a/b");
        let h = head("GET /a%20b HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(h.path, "/a b");
        let h = head("GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(h.path, "/");
    }

    #[test]
    fn rejects_dangerous_paths() {
        for bad in [
            "/a/../b",
            "/a/./b",
            "/%2e%2e/x",
            "/%2E%2E",
            "/a%2Fb",
            "/a%5Cb",
            "/a%00b",
            "/a%zz",
            "/a%4",
            "/a#frag",
        ] {
            let raw = format!("GET {bad} HTTP/1.1\r\nHost: x\r\n\r\n");
            assert!(
                matches!(head(&raw), Err(ParseError::BadRequest(_))),
                "{bad} should be rejected"
            );
        }
    }

    #[test]
    fn double_encoding_is_not_decoded_twice() {
        let h = head("GET /%252e%252e HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(h.path, "/%2e%2e");
    }

    #[test]
    fn rejects_smuggling_shapes() {
        // CL + TE
        let r = head(
            "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\n",
        );
        assert!(matches!(r, Err(ParseError::BadRequest(_))));
        // TE alone: unsupported
        let r = head("POST / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n");
        assert!(matches!(r, Err(ParseError::NotImplemented(_))));
        // duplicate CL, even if equal
        let r =
            head("POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\n");
        assert!(matches!(r, Err(ParseError::BadRequest(_))));
        // non-decimal CL
        for v in ["+1", "-1", "1 2", "0x10", "", "1e3"] {
            let raw = format!("POST / HTTP/1.1\r\nHost: x\r\nContent-Length: {v}\r\n\r\n");
            assert!(head(&raw).is_err(), "CL `{v}` should be rejected");
        }
        // obs-fold
        let r = head("GET / HTTP/1.1\r\nHost: x\r\nFoo: a\r\n b\r\n\r\n");
        assert!(matches!(r, Err(ParseError::BadRequest(_))));
        // space before colon
        let r = head("GET / HTTP/1.1\r\nHost: x\r\nFoo : a\r\n\r\n");
        assert!(matches!(r, Err(ParseError::BadRequest(_))));
        // bare LF
        let r = head("GET / HTTP/1.1\nHost: x\n\n");
        assert!(matches!(r, Err(ParseError::BadRequest(_))));
    }

    #[test]
    fn host_rules() {
        assert!(head("GET / HTTP/1.1\r\n\r\n").is_err());
        assert!(head("GET / HTTP/1.0\r\n\r\n").is_ok());
        assert!(head("GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n").is_err());
    }

    #[test]
    fn huge_content_length_is_refused_without_allocating() {
        let r = head("POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 99999999999\r\n\r\n");
        assert_eq!(r.err(), Some(ParseError::BodyTooLarge));
    }

    #[test]
    fn size_limits() {
        let long = "a".repeat(9000);
        let raw = format!("GET /{long} HTTP/1.1\r\nHost: x\r\n\r\n");
        assert_eq!(head(&raw).err(), Some(ParseError::UriTooLong));

        let big = "v".repeat(17000);
        let raw = format!("GET / HTTP/1.1\r\nHost: x\r\nFoo: {big}\r\n\r\n");
        assert_eq!(head(&raw).err(), Some(ParseError::HeaderTooLarge));

        let mut raw = String::from("GET / HTTP/1.1\r\nHost: x\r\n");
        for i in 0..70 {
            raw.push_str(&format!("H{i}: v\r\n"));
        }
        raw.push_str("\r\n");
        assert_eq!(head(&raw).err(), Some(ParseError::HeaderTooLarge));
    }

    #[test]
    fn control_chars_in_header_value_rejected() {
        let r = head("GET / HTTP/1.1\r\nHost: x\r\nFoo: a\x01b\r\n\r\n");
        assert!(matches!(r, Err(ParseError::BadRequest(_))));
    }

    #[test]
    fn repeated_headers_are_joined() {
        let h =
            head("GET / HTTP/1.1\r\nHost: x\r\nA: 1\r\nA: 2\r\nCookie: a=1\r\nCookie: b=2\r\n\r\n")
                .unwrap();
        assert_eq!(h.headers["a"], "1, 2");
        assert_eq!(h.headers["cookie"], "a=1; b=2");
    }

    #[test]
    fn body_reading() {
        let mut r: &[u8] = b"hello";
        assert_eq!(read_body(&mut r, 5).unwrap(), b"hello");
        let mut r: &[u8] = b"hi";
        assert!(read_body(&mut r, 5).is_err());
    }

    #[test]
    fn urlencoded() {
        let q = parse_urlencoded("a=1&b=two%20words&c=x+y&d&e=%zz");
        assert_eq!(q[0], ("a".into(), "1".into()));
        assert_eq!(q[1], ("b".into(), "two words".into()));
        assert_eq!(q[2], ("c".into(), "x y".into()));
        assert_eq!(q[3], ("d".into(), "".into()));
        assert_eq!(q[4], ("e".into(), "%zz".into()));
    }

    #[test]
    fn extensions_roundtrip() {
        let mut r = Request::new("GET", "/x?y=1");
        assert_eq!(r.path, "/x");
        assert_eq!(r.query_param("y").as_deref(), Some("1"));
        r.extensions.insert(42u32);
        assert_eq!(r.extensions.get::<u32>(), Some(&42));
        assert_eq!(r.extensions.get::<u64>(), None);
    }

    #[test]
    fn request_ids_are_unique_and_safe() {
        let a = new_request_id();
        let b = new_request_id();
        assert_ne!(a, b);
        assert!(is_safe_request_id(&a));
        assert!(!is_safe_request_id("bad id\r\n"));
    }
}
