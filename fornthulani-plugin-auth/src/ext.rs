//! `Request` extension trait and the `Provide` middleware.

use crate::api_key::ApiKeyIdentity;
use crate::csrf::CsrfToken;
use crate::jwt::{Claims, Jwt};
use crate::session::Session;
use crate::util::require_ext;
use fornthulani::{Middleware, Request, Response, ThulaniError};

/// Accessors for everything the auth middleware attaches to a request.
///
/// "Missing" means two different things, so they map to different errors:
/// a middleware that is not installed is a server bug (500), while
/// unauthenticated input is the client's problem (401).
pub trait AuthRequestExt {
    /// The session handle (requires `SessionLayer`).
    fn session(&self) -> Result<&Session, ThulaniError>;

    /// Verified JWT claims (requires `JwtAuth<T>`). 401 if absent, which
    /// only happens on `JwtAuth::optional` routes.
    fn claims<T: Send + Sync + 'static>(&self) -> Result<&Claims<T>, ThulaniError>;

    /// The `Jwt` signer, to issue or refresh tokens (requires `JwtAuth`
    /// or `Provide(jwt)`).
    fn jwt(&self) -> Result<&Jwt, ThulaniError>;

    /// Identifier of the API key used (requires `ApiKeyAuth`).
    fn api_key_id(&self) -> Result<&str, ThulaniError>;

    /// CSRF token to embed in a form (requires `Csrf`).
    fn csrf_token(&self) -> Result<&str, ThulaniError>;

    /// A value attached with [`Provide`].
    fn provided<T: Send + Sync + 'static>(&self) -> Result<&T, ThulaniError>;
}

impl AuthRequestExt for Request {
    fn session(&self) -> Result<&Session, ThulaniError> {
        require_ext::<Session>(self, "SessionLayer")
    }

    fn claims<T: Send + Sync + 'static>(&self) -> Result<&Claims<T>, ThulaniError> {
        self.extensions
            .get::<Claims<T>>()
            .ok_or_else(|| crate::util::unauthorized("Bearer", "authentication required"))
    }

    fn jwt(&self) -> Result<&Jwt, ThulaniError> {
        require_ext::<Jwt>(self, "JwtAuth / Provide(Jwt)")
    }

    fn api_key_id(&self) -> Result<&str, ThulaniError> {
        require_ext::<ApiKeyIdentity>(self, "ApiKeyAuth").map(|i| i.0.as_str())
    }

    fn csrf_token(&self) -> Result<&str, ThulaniError> {
        require_ext::<CsrfToken>(self, "Csrf").map(|t| t.0.as_str())
    }

    fn provided<T: Send + Sync + 'static>(&self) -> Result<&T, ThulaniError> {
        require_ext::<T>(self, std::any::type_name::<T>())
    }
}

/// Make a shared value available to controllers.
///
/// fornthulani controllers are plain `fn` pointers and cannot capture
/// state, so services (the `Jwt` signer, a `PasswordHasher`, a per-user
/// `RateLimiter`, a DB pool) reach them through request extensions:
///
/// ```ignore
/// server.with_middleware(Provide(jwt.clone()))
///       .with_middleware(Provide(PasswordHasher::new()));
///
/// fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
///     let hasher = req.provided::<PasswordHasher>()?;
///     let token  = req.jwt()?.issue("user-1", NoClaims {})?;
///     ...
/// }
/// ```
///
/// `T` is cloned per request, so wrap heavy values in `Arc` (all the
/// types in this crate already are).
pub struct Provide<T>(pub T);

impl<T: Clone + Send + Sync + 'static> Middleware for Provide<T> {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        req.extensions.insert(self.0.clone());
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fornthulani::Status;

    #[test]
    fn missing_middleware_is_500_missing_auth_is_401() {
        let r = Request::new("GET", "/");
        assert_eq!(
            r.session().unwrap_err().status(),
            Status::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            r.csrf_token().unwrap_err().status(),
            Status::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            r.claims::<crate::jwt::NoClaims>().unwrap_err().status(),
            Status::UNAUTHORIZED
        );
    }

    #[test]
    fn provide_inserts() {
        let mut r = Request::new("GET", "/");
        Provide(41u32 + 1).before(&mut r).unwrap();
        assert_eq!(*r.provided::<u32>().unwrap(), 42);
    }
}
