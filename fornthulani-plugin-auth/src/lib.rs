//! # fornthulani-plugin-auth
//!
//! Authentication and request-security building blocks for
//! [`fornthulani`]:
//!
//! | Module          | What                                              |
//! |-----------------|---------------------------------------------------|
//! | [`password`]    | Argon2id hashing, rehash detection, timing guard  |
//! | [`api_key`]     | API keys, SHA-256 at rest, constant-time lookup   |
//! | [`jwt`]         | HS256 JWT, `exp`/`nbf`/`iat`, no `alg` confusion  |
//! | [`rate_limit`]  | Per-IP sliding-window limiter                     |
//! | [`csrf`]        | Signed, session-bound double-submit cookie        |
//! | [`session`]     | Database-backed cookie sessions                   |
//!
//! Everything plugs in through the framework's own [`fornthulani::Middleware`]
//! trait and `Request::extensions`; no framework changes are needed.
//!
//! ```ignore
//! use fornthulani_plugin_auth::prelude::*;
//!
//! let server = Server::api(router)
//!     .with_middleware(RateLimit::per_minute(300))
//!     .with_middleware(SessionLayer::new(SqliteStore::open("app.db")?))
//!     .with_middleware(Csrf::new(&csrf_secret)?.exempt("/api/"))
//!     .with_middleware(Provide(PasswordHasher::new()));
//! ```
//!
//! Recommended global order: `RateLimit` → `SessionLayer` → `Csrf` →
//! `Provide(..)`. Authentication (`JwtAuth`, `ApiKeyAuth`) and tighter
//! limits are usually attached per route with `.with(..)`.

pub mod api_key;
pub mod cookie;
pub mod csrf;
pub mod ext;
pub mod jwt;
pub mod password;
pub mod rate_limit;
pub mod session;
mod util;

pub use api_key::{ApiKeyAuth, ApiKeyIdentity, ApiKeys, secret_eq};
pub use cookie::{SameSite, SetCookie};
pub use csrf::{Csrf, CsrfToken};
pub use ext::{AuthRequestExt, Provide};
pub use jwt::{Audience, Claims, Jwt, JwtAuth, JwtError, NoClaims};
pub use password::{PasswordHasher, hash_password, needs_rehash, verify_dummy, verify_password};
pub use rate_limit::{ClientIp, Decision, RateLimit, RateLimitInfo, RateLimiter};
#[cfg(feature = "sqlite")]
pub use session::SqliteStore;
pub use session::{
    MemoryStore, Session, SessionConfig, SessionLayer, SessionRecord, SessionStore, StoreError,
};
pub use util::{ct_eq, random_token};

/// `use fornthulani_plugin_auth::prelude::*;`
pub mod prelude {
    #[cfg(feature = "sqlite")]
    pub use crate::SqliteStore;
    pub use crate::{
        ApiKeyAuth, ApiKeys, AuthRequestExt, Claims, Csrf, Jwt, JwtAuth, MemoryStore, NoClaims,
        PasswordHasher, Provide, RateLimit, RateLimiter, Session, SessionLayer, SessionStore,
    };
}
