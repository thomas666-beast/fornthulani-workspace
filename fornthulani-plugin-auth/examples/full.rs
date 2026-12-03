//! Every feature of fornthulani-plugin-auth in one small app.
//!
//!     cargo run --example full --features sqlite
//!
//! Browser flow (session + CSRF):
//!     curl -c jar -b jar localhost:8080/csrf                       # get token
//!     curl -c jar -b jar -H "X-CSRF-Token: <token>" \
//!          -H 'content-type: application/json' \
//!          -d '{"email":"a@b.c","password":"hunter2hunter2"}' localhost:8080/register
//!     ... /login (same), then:  curl -b jar localhost:8080/me
//!
//! API flow (JWT): POST /login returns {"token": ...};
//!     curl -H "Authorization: Bearer <token>" localhost:8080/api/me
//!
//! Service flow (API key):
//!     curl -H "X-API-Key: <printed at startup>" localhost:8080/internal/stats

use fornthulani::{Params, Request, Response, Router, Server, Status, ThulaniError};
use fornthulani_plugin_auth::prelude::*;
use fornthulani_plugin_auth::random_token;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Demo user table. In a real app this is your database.
#[derive(Clone, Default)]
struct Users(Arc<Mutex<HashMap<String, String>>>); // email -> argon2 PHC

#[derive(Deserialize)]
struct Credentials {
    email: String,
    password: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Role {
    role: String,
}

fn body<T: serde::de::DeserializeOwned>(req: &Request) -> Result<T, ThulaniError> {
    serde_json::from_slice(&req.body).map_err(|_| ThulaniError::BadRequest("invalid json".into()))
}

fn csrf(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::json(
        Status::OK,
        &serde_json::json!({ "csrf": req.csrf_token()? }),
    ))
}

fn register(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let c: Credentials = body(req)?;
    if c.password.len() < 12 {
        return Err(ThulaniError::Unprocessable(
            "password must be at least 12 characters".into(),
        ));
    }
    let phc = req.provided::<PasswordHasher>()?.hash(&c.password)?;
    let users = req.provided::<Users>()?;
    let mut map = users
        .0
        .lock()
        .map_err(|_| ThulaniError::Internal("poisoned".into()))?;
    if map.contains_key(&c.email) {
        return Err(ThulaniError::Conflict("email already registered".into()));
    }
    map.insert(c.email, phc);
    Ok(Response::empty(Status::CREATED))
}

fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let c: Credentials = body(req)?;
    let hasher = req.provided::<PasswordHasher>()?;
    let stored = req
        .provided::<Users>()?
        .0
        .lock()
        .map_err(|_| ThulaniError::Internal("poisoned".into()))?
        .get(&c.email)
        .cloned();

    let ok = match &stored {
        Some(phc) => hasher.verify(&c.password, phc),
        None => hasher.verify_dummy(&c.password), // same timing for unknown emails
    };
    if !ok {
        return Err(ThulaniError::Unauthorized(
            "invalid email or password".into(),
        ));
    }
    if let Some(phc) = &stored
        && hasher.needs_rehash(phc)
    {
        let new = hasher.hash(&c.password)?;
        if let Ok(mut m) = req.provided::<Users>()?.0.lock() {
            m.insert(c.email.clone(), new);
        }
    }

    // Session (browser) ...
    let session = req.session()?;
    session.regenerate();
    session.insert("email", &c.email)?;

    // ... and a JWT (API clients). Use whichever your client needs.
    let token = req.jwt()?.issue(
        &c.email,
        Role {
            role: "user".into(),
        },
    )?;
    Ok(Response::json(
        Status::OK,
        &serde_json::json!({ "token": token }),
    ))
}

fn me(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let email: String = req
        .session()?
        .get("email")
        .ok_or_else(|| ThulaniError::Unauthorized("log in first".into()))?;
    Ok(Response::json(
        Status::OK,
        &serde_json::json!({ "email": email }),
    ))
}

fn logout(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    req.session()?.destroy();
    Ok(Response::empty(Status::NO_CONTENT))
}

fn api_me(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let c = req.claims::<Role>()?;
    Ok(Response::json(
        Status::OK,
        &serde_json::json!({ "sub": c.sub, "role": c.data.role, "exp": c.exp }),
    ))
}

fn stats(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let users = req
        .provided::<Users>()?
        .0
        .lock()
        .map(|m| m.len())
        .unwrap_or(0);
    Ok(Response::json(
        Status::OK,
        &serde_json::json!({ "caller": req.api_key_id()?, "users": users }),
    ))
}

fn secret(name: &str) -> Vec<u8> {
    // Production: load from the environment / a secret manager.
    std::env::var(name)
        .map(String::into_bytes)
        .unwrap_or_else(|_| random_token().into_bytes())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let jwt = Jwt::new(&secret("JWT_SECRET"))?
        .issuer("fornthulani-demo")
        .audience("fornthulani-demo")
        .ttl(Duration::from_secs(15 * 60));

    let service_key = ApiKeys::generate("fth_live");
    println!("demo API key: {service_key}");
    let keys = ApiKeys::new().with_key("stats-dashboard", &service_key);

    let mut router = Router::new();
    router.get("/csrf", csrf);
    router
        .post("/register", register)
        .with(RateLimit::per_hour(20));
    router.post("/login", login).with(RateLimit::per_minute(5));
    router.post("/logout", logout);
    router.get("/me", me);
    router
        .get("/api/me", api_me)
        .with(JwtAuth::<Role>::new(jwt.clone()));
    router
        .get("/internal/stats", stats)
        .with(ApiKeyAuth::new(keys));

    let sessions = SessionLayer::new(SqliteStore::open("sessions.db")?).secure(false); // plain-HTTP demo on localhost; keep `true` in production
    sessions.spawn_cleanup(Duration::from_secs(600))?;

    let server = Server::api(router)
        .with_middleware(RateLimit::per_minute(300))
        .with_middleware(sessions)
        .with_middleware(
            Csrf::new(&secret("CSRF_SECRET"))?
                .secure(false)
                .exempt("/api/")
                .exempt("/internal/"),
        )
        .with_middleware(Provide(PasswordHasher::new()))
        .with_middleware(Provide(Users::default()))
        .with_middleware(Provide(jwt));

    println!("listening on http://127.0.0.1:8080");
    server.run_blocking("127.0.0.1:8080")?;
    Ok(())
}
