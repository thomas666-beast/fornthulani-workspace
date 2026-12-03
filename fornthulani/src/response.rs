use crate::request::is_token;
use crate::status::Status;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

// ---------------------------------------------------------------------
// header safety
// ---------------------------------------------------------------------

/// Remove every control character (CR, LF, NUL, ...) from a header value.
/// Header values containing CR/LF are how response-splitting attacks work.
pub(crate) fn clean_value(v: &str) -> String {
    v.chars()
        .filter(|c| *c == '\t' || !c.is_control())
        .collect()
}

/// Headers that only the framework may write: letting a handler set them
/// would allow framing confusion.
fn is_reserved(lower_name: &str) -> bool {
    matches!(
        lower_name,
        "content-length" | "transfer-encoding" | "connection"
    )
}

fn push_header(buf: &mut String, name: &str, value: &str) {
    if !is_token(name) || is_reserved(&name.to_ascii_lowercase()) {
        return;
    }
    buf.push_str(name);
    buf.push_str(": ");
    buf.push_str(&clean_value(value));
    buf.push_str("\r\n");
}

/// Set `name` unless a header with that name (case-insensitive) exists.
pub(crate) fn set_if_absent(headers: &mut Vec<(String, String)>, name: &str, value: &str) {
    if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(name)) {
        headers.push((name.to_string(), value.to_string()));
    }
}

// ---------------------------------------------------------------------
// Response
// ---------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Response {
    pub status: Status,
    pub content_type: String,
    pub body: Vec<u8>,
    pub extra_headers: Vec<(String, String)>,
}

impl Response {
    pub fn new(status: Status, content_type: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            content_type: content_type.to_string(),
            body,
            extra_headers: Vec::new(),
        }
    }

    /// An empty response (e.g. `204 No Content`).
    pub fn empty(status: Status) -> Self {
        Self::new(status, "text/plain; charset=utf-8", Vec::new())
    }

    pub fn text(status: Status, body: &str) -> Self {
        Self::new(
            status,
            "text/plain; charset=utf-8",
            body.as_bytes().to_vec(),
        )
    }

    pub fn json<T: serde::Serialize>(status: Status, value: &T) -> Self {
        match serde_json::to_vec(value) {
            Ok(body) => Self::new(status, "application/json", body),
            Err(e) => {
                eprintln!("[fornthulani] json serialisation failed: {e}");
                Self::json_message(Status::INTERNAL_SERVER_ERROR, "Internal Server Error")
            }
        }
    }

    /// `{"message": "..."}` — the framework's standard JSON error shape.
    pub fn json_message(status: Status, message: &str) -> Self {
        let body = serde_json::json!({ "message": message });
        Self::new(
            status,
            "application/json",
            serde_json::to_vec(&body).unwrap_or_default(),
        )
    }

    pub fn msgpack<T: serde::Serialize>(status: Status, value: &T) -> Self {
        match rmp_serde::to_vec_named(value) {
            Ok(body) => Self::new(status, "application/msgpack", body),
            Err(e) => {
                eprintln!("[fornthulani] msgpack serialisation failed: {e}");
                Self::json_message(Status::INTERNAL_SERVER_ERROR, "Internal Server Error")
            }
        }
    }

    pub fn header(mut self, k: &str, v: &str) -> Self {
        self.extra_headers.push((k.to_string(), v.to_string()));
        self
    }

    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.extra_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn write_to<W: Write>(&self, w: &mut W) -> io::Result<()> {
        let mut head = String::with_capacity(256);
        head.push_str(&format!("HTTP/1.1 {}\r\n", self.status));
        head.push_str(&format!(
            "Content-Type: {}\r\n",
            clean_value(&self.content_type)
        ));
        head.push_str(&format!("Content-Length: {}\r\n", self.body.len()));
        head.push_str("Connection: close\r\n");
        for (k, v) in &self.extra_headers {
            push_header(&mut head, k, v);
        }
        head.push_str("\r\n");
        w.write_all(head.as_bytes())?;
        w.write_all(&self.body)?;
        w.flush()
    }
}

// ---------------------------------------------------------------------
// streaming files
// ---------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct FileStream {
    pub path: PathBuf,
    pub content_type: String,
    pub size: u64,
    pub filename: String,
    pub extra_headers: Vec<(String, String)>,
}

impl FileStream {
    /// Open any path. **Do not pass a path built from user input here** —
    /// use [`FileStream::open_within`], which confines it to a directory.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let meta = std::fs::metadata(&path)?;
        if !meta.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "path is not a regular file",
            ));
        }
        let content_type = mime_guess::from_path(&path)
            .first_or_octet_stream()
            .essence_str()
            .to_string();
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("download")
            .to_string();
        Ok(Self {
            path,
            content_type,
            size: meta.len(),
            filename,
            extra_headers: Vec::new(),
        })
    }

    /// Open `relative` inside `root`, refusing anything that escapes it
    /// (`..`, absolute paths, symlinks pointing outside).
    pub fn open_within(root: impl AsRef<Path>, relative: &str) -> io::Result<Self> {
        let denied = || io::Error::new(io::ErrorKind::PermissionDenied, "path escapes root");
        if relative.contains('\0') {
            return Err(denied());
        }
        for c in Path::new(relative).components() {
            if !matches!(c, Component::Normal(_)) {
                return Err(denied());
            }
        }
        let root = root.as_ref().canonicalize()?;
        let candidate = root.join(relative).canonicalize()?;
        if !candidate.starts_with(&root) {
            return Err(denied());
        }
        Self::open(candidate)
    }

    pub fn write_to<W: Write>(&self, w: &mut W) -> io::Result<()> {
        let mut head = String::with_capacity(256);
        head.push_str("HTTP/1.1 200 OK\r\n");
        head.push_str(&format!(
            "Content-Type: {}\r\n",
            clean_value(&self.content_type)
        ));
        head.push_str(&format!("Content-Length: {}\r\n", self.size));
        head.push_str(&format!(
            "Content-Disposition: {}\r\n",
            content_disposition(&self.filename)
        ));
        head.push_str("X-Content-Type-Options: nosniff\r\n");
        head.push_str("Connection: close\r\n");
        for (k, v) in &self.extra_headers {
            if !k.eq_ignore_ascii_case("x-content-type-options")
                && !k.eq_ignore_ascii_case("content-disposition")
                && !k.eq_ignore_ascii_case("content-type")
            {
                push_header(&mut head, k, v);
            }
        }
        head.push_str("\r\n");
        w.write_all(head.as_bytes())?;

        // Copy at most `size` bytes: if the file grew after we stat'ed it we
        // must not send more than the Content-Length we promised.
        let f = File::open(&self.path)?;
        let mut limited = f.take(self.size);
        io::copy(&mut limited, w)?;
        w.flush()
    }
}

/// `attachment; filename="ascii-fallback"; filename*=UTF-8''percent-encoded`
fn content_disposition(filename: &str) -> String {
    let ascii: String = filename
        .chars()
        .map(|c| {
            if (c.is_ascii_graphic() && c != '"' && c != '\\' && c != '%') || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();

    let mut encoded = String::new();
    for b in filename.bytes() {
        let keep = b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'!' | b'#' | b'$' | b'&' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~'
            );
        if keep {
            encoded.push(b as char);
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

// ---------------------------------------------------------------------
// unified body
// ---------------------------------------------------------------------

pub enum Body {
    Buffered(Response),
    Stream(FileStream),
}

impl Body {
    pub fn write_to<W: Write>(&self, w: &mut W) -> io::Result<()> {
        match self {
            Body::Buffered(r) => r.write_to(w),
            Body::Stream(s) => s.write_to(w),
        }
    }

    pub fn headers_mut(&mut self) -> &mut Vec<(String, String)> {
        match self {
            Body::Buffered(r) => &mut r.extra_headers,
            Body::Stream(s) => &mut s.extra_headers,
        }
    }
}

impl From<Response> for Body {
    fn from(r: Response) -> Self {
        Body::Buffered(r)
    }
}

impl From<FileStream> for Body {
    fn from(s: FileStream) -> Self {
        Body::Stream(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(r: &Response) -> String {
        let mut out = Vec::new();
        r.write_to(&mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn strips_crlf_from_header_values() {
        let r = Response::text(Status::OK, "x").header("X-A", "ok\r\nSet-Cookie: pwned=1");
        let s = render(&r);
        assert!(s.contains("X-A: okSet-Cookie: pwned=1\r\n"));
        assert!(!s.contains("\r\nSet-Cookie"));
    }

    #[test]
    fn drops_invalid_and_reserved_header_names() {
        let r = Response::text(Status::OK, "x")
            .header("Bad Name", "v")
            .header("X-Evil\r\nInjected", "v")
            .header("Content-Length", "9999")
            .header("Transfer-Encoding", "chunked")
            .header("Connection", "keep-alive");
        let s = render(&r);
        assert!(!s.contains("Bad Name"));
        assert!(!s.contains("Injected"));
        assert!(!s.contains("9999"));
        assert!(!s.contains("chunked"));
        assert!(!s.contains("keep-alive"));
        assert!(s.contains("Content-Length: 1\r\n"));
    }

    #[test]
    fn content_disposition_is_escaped() {
        let d = content_disposition("a\"b\r\nc%.txt");
        assert!(!d.contains('\r') && !d.contains('\n'));
        assert!(d.starts_with("attachment; filename=\"a_b__c_.txt\""));
        assert!(d.contains("filename*=UTF-8''a%22b%0D%0Ac%25.txt"));
        assert!(content_disposition("héllo.txt").contains("h%C3%A9llo.txt"));
    }

    #[test]
    fn open_within_blocks_escape() {
        let root = std::env::temp_dir().join(format!("fth-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("sub/a.txt"), b"hi").unwrap();
        std::fs::write(root.parent().unwrap().join("fth-outside.txt"), b"secret").unwrap();

        assert!(FileStream::open_within(&root, "sub/a.txt").is_ok());
        assert!(FileStream::open_within(&root, "../fth-outside.txt").is_err());
        assert!(FileStream::open_within(&root, "/etc/passwd").is_err());
        assert!(FileStream::open_within(&root, "sub/../../fth-outside.txt").is_err());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(std::env::temp_dir().join("fth-outside.txt"));
    }

    #[test]
    fn set_if_absent_is_case_insensitive() {
        let mut h = vec![("cache-control".to_string(), "max-age=5".to_string())];
        set_if_absent(&mut h, "Cache-Control", "no-store");
        assert_eq!(h.len(), 1);
        set_if_absent(&mut h, "X-New", "1");
        assert_eq!(h.len(), 2);
    }
}
