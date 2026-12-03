use fornthulani::{Request, Server, ThulaniError};
use fornthulani_plugin_auth::prelude::*;
use fornthulani_plugin_orm::Model;

use crate::models::user::User;

pub fn init_from_server(server: Server, jwt: Jwt) -> Server {
    let cfg = match server.app_config::<crate::config::Config>() {
        Some(c) => c.clone(),
        None => {
            eprintln!("[auth] no app config on server");
            return server;
        }
    };

    let hasher = PasswordHasher::new();

    server
        .with_middleware(RateLimit::per_minute(cfg.auth.rate_per_minute))
        .with_middleware(Provide(hasher))
        .with_middleware(Provide(jwt))
}

/// The app's JWT signer/verifier, built once from `[auth]` + `JWT_SECRET`.
pub fn jwt() -> Jwt {
    static JWT: std::sync::OnceLock<Jwt> = std::sync::OnceLock::new();
    JWT.get_or_init(|| {
        let cfg = &crate::config::get().auth;
        Jwt::new(cfg.jwt_secret.as_bytes())
            .expect("JWT_SECRET is checked at startup")
            .issuer(&cfg.issuer)
            .audience(&cfg.audience)
            .ttl(std::time::Duration::from_secs(cfg.token_ttl_secs))
    })
    .clone()
}

/// Route middleware: `401` unless a valid `Authorization: Bearer` token.
pub fn required() -> JwtAuth<NoClaims> {
    JwtAuth::<NoClaims>::new(jwt())
}

/// The signed-in user (on a route with `required()`). `401` without a
/// valid token or when the user no longer exists.
pub fn user(req: &Request) -> Result<User, ThulaniError> {
    let claims = req.claims::<NoClaims>()?;
    let id: i64 = claims
        .sub
        .as_deref()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| ThulaniError::Unauthorized("invalid subject".into()))?;
    User::find(id)?.ok_or_else(|| ThulaniError::Unauthorized("unknown user".into()))
}
