use crate::response::Response;
use crate::status::Status;

#[derive(Debug)]
#[non_exhaustive]
pub enum ThulaniError {
    Io(std::io::Error),
    NotFound(String),
    MethodNotAllowed(String),
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    Conflict(String),
    PayloadTooLarge(String),
    UnsupportedMediaType(String),
    Unprocessable(String),
    TooManyRequests(String),
    Internal(String),
    /// A fully formed response travelling down the error path (validation
    /// failures with their per-field JSON body, rate-limit replies with
    /// `Retry-After`, ...). Lets plugins use `?` for any early return.
    Response(Box<Response>),
}

impl std::fmt::Display for ThulaniError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThulaniError::Io(e) => write!(f, "io error: {e}"),
            ThulaniError::NotFound(s) => write!(f, "not found: {s}"),
            ThulaniError::MethodNotAllowed(s) => write!(f, "method not allowed: {s}"),
            ThulaniError::BadRequest(s) => write!(f, "bad request: {s}"),
            ThulaniError::Unauthorized(s) => write!(f, "unauthorized: {s}"),
            ThulaniError::Forbidden(s) => write!(f, "forbidden: {s}"),
            ThulaniError::Conflict(s) => write!(f, "conflict: {s}"),
            ThulaniError::PayloadTooLarge(s) => write!(f, "payload too large: {s}"),
            ThulaniError::UnsupportedMediaType(s) => write!(f, "unsupported media type: {s}"),
            ThulaniError::Unprocessable(s) => write!(f, "unprocessable: {s}"),
            ThulaniError::TooManyRequests(s) => write!(f, "too many requests: {s}"),
            ThulaniError::Internal(s) => write!(f, "internal error: {s}"),
            ThulaniError::Response(r) => write!(f, "response {}", r.status),
        }
    }
}

impl std::error::Error for ThulaniError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ThulaniError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for ThulaniError {
    fn from(e: std::io::Error) -> Self {
        ThulaniError::Io(e)
    }
}

impl ThulaniError {
    pub fn status(&self) -> Status {
        match self {
            ThulaniError::NotFound(_) => Status::NOT_FOUND,
            ThulaniError::MethodNotAllowed(_) => Status::METHOD_NOT_ALLOWED,
            ThulaniError::BadRequest(_) => Status::BAD_REQUEST,
            ThulaniError::Unauthorized(_) => Status::UNAUTHORIZED,
            ThulaniError::Forbidden(_) => Status::FORBIDDEN,
            ThulaniError::Conflict(_) => Status::CONFLICT,
            ThulaniError::PayloadTooLarge(_) => Status::PAYLOAD_TOO_LARGE,
            ThulaniError::UnsupportedMediaType(_) => Status::UNSUPPORTED_MEDIA_TYPE,
            ThulaniError::Unprocessable(_) => Status::UNPROCESSABLE_ENTITY,
            ThulaniError::TooManyRequests(_) => Status::TOO_MANY_REQUESTS,
            ThulaniError::Io(_) | ThulaniError::Internal(_) => Status::INTERNAL_SERVER_ERROR,
            ThulaniError::Response(r) => r.status,
        }
    }

    /// Convert to the response sent to the client.
    ///
    /// Server-side failures (`Io`, `Internal`) **never** put their message
    /// on the wire: it can contain file paths, SQL, or other internals. It
    /// goes to stderr instead and the client sees a generic 500.
    pub fn into_response(self) -> Response {
        match self {
            ThulaniError::Response(r) => *r,
            ThulaniError::Io(_) | ThulaniError::Internal(_) => {
                eprintln!("[fornthulani] {self}");
                Response::text(Status::INTERNAL_SERVER_ERROR, "Internal Server Error")
            }
            other => {
                let status = other.status();
                Response::text(status, &other.to_string())
            }
        }
    }
}
