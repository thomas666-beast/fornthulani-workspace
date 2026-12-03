//! JSON body parsing for fornthulani.
//!
//! Adds a single method to [`fornthulani::Request`]:
//!
//! ```no_run
//! use fornthulani::{Params, Request, Response, Status, ThulaniError};
//! use fornthulani_plugin_json_body::JsonBody;
//! use serde::Deserialize;
//!
//! #[derive(Deserialize)]
//! struct NewUser { name: String }
//!
//! fn create(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
//!     let input: NewUser = req.json()?;
//!     Ok(Response::json(Status::CREATED, &input.name))
//! }
//! ```
//!
//! The body size is already capped by the server
//! (`ServerConfig::max_body_bytes`), and `serde_json` limits nesting depth,
//! so a hostile document cannot exhaust memory or the stack.

use fornthulani::{Request, ThulaniError};

/// Extension trait adding `.json::<T>()` to `fornthulani::Request`.
pub trait JsonBody {
    fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, ThulaniError>;

    /// `true` if the request declares a JSON media type
    /// (`application/json` or any `application/*+json`).
    fn is_json(&self) -> bool;
}

impl JsonBody for Request {
    fn is_json(&self) -> bool {
        match self.media_type() {
            Some(mt) => {
                mt == "application/json"
                    || (mt.starts_with("application/") && mt.ends_with("+json"))
            }
            None => false,
        }
    }

    fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, ThulaniError> {
        // 1. content-type check (415 if it is not JSON)
        if !self.is_json() {
            return Err(ThulaniError::UnsupportedMediaType(
                "expected Content-Type: application/json".into(),
            ));
        }

        // 2. empty body
        if self.body.is_empty() {
            return Err(ThulaniError::BadRequest("empty body".into()));
        }

        // 3. parse
        serde_json::from_slice(&self.body)
            .map_err(|e| ThulaniError::BadRequest(format!("invalid json: {e}")))
    }
}
