# fornthulani-plugin-auth

Authentication and request-security plugin for **fornthulani**. Built entirely on the framework's
`Middleware` trait and `Request::extensions`, with no changes to the core.

| Feature | Type | Key properties |
|---|---|---|
| Password hashing | `PasswordHasher`, `hash_password`, `verify_password` | Argon2id v0x13, OWASP params (19 MiB, t=2, p=1), PHC strings, `needs_rehash`, `verify_dummy` against user enumeration, concurrency gate against RAM exhaustion |
| API keys | `ApiKeys`, `ApiKeyAuth` | SHA-256 at rest, constant-time scan of **all** keys (no early exit), `X-API-Key` or Bearer |
| JWT | `Jwt`, `JwtAuth<T>`, `Claims<T>` | HS256 only, `alg` pinned before any crypto (`none`/RS*/ES*/HS384 refused), `crit` refused, MAC checked before payload parse, `exp` required, `nbf`/`iat`/`iss`/`aud`, leeway, key rotation, >= 32-byte secret |
| Rate limiting | `RateLimit`, `RateLimiter<K>` | Sliding-window counter, IPv6 grouped by /64, trusted-proxy `X-Forwarded-For`, bounded memory (fail closed), `Retry-After` + `RateLimit-*` headers |
| CSRF | `Csrf` | Signed double-submit (HMAC, session-bound), `__Host-` cookie, header or `_csrf` form field, `Sec-Fetch-Site` check, auto-rotation on login/logout |
| Sessions | `SessionLayer`, `Session`, `SessionStore` | DB-backed, `sha256(id)` stored (DB leak cannot hijack), `__Host-sid; HttpOnly; Secure; SameSite=Lax`, idle + absolute timeouts, `regenerate()` against fixation, lazy creation, `MemoryStore` + `SqliteStore` (feature `sqlite`) |

## Install

```toml
[dependencies]
fornthulani-plugin-auth = { path = "../fornthulani-plugin-auth", features = ["sqlite"] }
```

## Wiring

```rust
use fornthulani_plugin_auth::prelude::*;

let jwt = Jwt::new(&jwt_secret)?.issuer("bookmark-api").audience("bookmark-web");

let mut router = Router::new();
router.post("/login", login).with(RateLimit::per_minute(5));            // brute force
router.get("/api/me", api_me).with(JwtAuth::<Role>::new(jwt.clone()));  // stateless
router.get("/internal/stats", stats).with(ApiKeyAuth::new(keys));        // services

let server = Server::api(router)
    .with_middleware(RateLimit::per_minute(300))                         // 1. global limit
    .with_middleware(SessionLayer::new(SqliteStore::open("app.db")?))    // 2. sessions
    .with_middleware(Csrf::new(&csrf_secret)?.exempt("/api/"))           // 3. CSRF (after sessions)
    .with_middleware(Provide(PasswordHasher::new()))                     // 4. services for controllers
    .with_middleware(Provide(jwt));
```

**Order matters:** `SessionLayer` must come before `Csrf` so CSRF tokens are bound to the session.

Controllers are plain `fn` pointers and cannot capture state, so services reach them through
`Provide(..)` and the `AuthRequestExt` trait:

```rust
fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let hasher = req.provided::<PasswordHasher>()?;
    let ok = match db_lookup(&email) {
        Some(phc) => hasher.verify(&password, &phc),
        None => hasher.verify_dummy(&password),   // same timing for unknown users
    };
    if !ok { return Err(ThulaniError::Unauthorized("invalid credentials".into())); }

    let s = req.session()?;
    s.regenerate();                              // always on login
    s.insert("user_id", user_id)?;

    let token = req.jwt()?.issue(&user_id.to_string(), Role { role: "user".into() })?;
    Ok(Response::json(Status::OK, &serde_json::json!({ "token": token })))
}
```

| Accessor | Requires | Missing middleware | Missing credentials |
|---|---|---|---|
| `req.session()?` | `SessionLayer` | 500 | – |
| `req.claims::<T>()?` | `JwtAuth<T>` | – | 401 |
| `req.jwt()?` | `JwtAuth` or `Provide(jwt)` | 500 | – |
| `req.api_key_id()?` | `ApiKeyAuth` | 500 | – |
| `req.csrf_token()?` | `Csrf` | 500 | – |
| `req.provided::<T>()?` | `Provide(T)` | 500 | – |

## Using it with `plugins::register` + `app_config`

```rust
pub fn register(server: Server) -> Server {
    let cfg = server.app_config::<AppConfig>().expect("app config").clone();
    let jwt = Jwt::new(cfg.jwt_secret.as_bytes()).unwrap();
    server
        .with_middleware(RateLimit::per_minute(cfg.rate_per_minute))
        .with_middleware(SessionLayer::new(SqliteStore::open(&cfg.db_path).unwrap()))
        .with_middleware(Csrf::new(cfg.csrf_secret.as_bytes()).unwrap().exempt("/api/"))
        .with_middleware(Provide(jwt))
}
```

## Custom session database

```rust
impl SessionStore for PgStore {
    fn load(&self, key: &str) -> Result<Option<SessionRecord>, StoreError> { /* SELECT */ }
    fn save(&self, key: &str, r: &SessionRecord) -> Result<(), StoreError> { /* UPSERT */ }
    fn delete(&self, key: &str) -> Result<(), StoreError> { /* DELETE */ }
    fn delete_expired(&self, now: u64) -> Result<usize, StoreError> { /* DELETE WHERE expires_at <= now */ }
}
```

`key` is already `sha256(session_id)`. Call `layer.spawn_cleanup(Duration::from_secs(600))` to purge expired rows.

## Behind a reverse proxy

```rust
let ip = ClientIp::new().trust_proxy("10.0.0.2".parse()?);
server.with_middleware(RateLimit::per_minute(300).client_ip(ip))
```

Without this, `X-Forwarded-For` is ignored, so clients cannot spoof it. That also means every request appears to come from the proxy.

## Local development over plain HTTP

`__Host-` cookies require `Secure`. For `http://localhost` only:
`SessionLayer::new(..).secure(false)` and `Csrf::new(..)?.secure(false)` (cookies become `sid` / `csrf`).
Keep the defaults in production.

## Known limits

- Session changes are saved in the `after` hook, which fornthulani runs only for **buffered** responses. Don't modify the session in `stream_get` controllers.
- Rate-limit counters are in-process. With several instances, each one limits on its own.
- JWTs are stateless: to revoke one before `exp`, keep a deny-list of `jti` values, or use short TTLs plus sessions.

## Tests

```
cargo test --features sqlite      # 49 unit + 2 end-to-end (real TCP) + doctest
cargo run --example full --features sqlite
```
