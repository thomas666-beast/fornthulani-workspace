# 29. Reference: authentication and security

The auth plugin (`fornthulani-plugin-auth`). Guided introductions:
[authentication](10-authentication.md) and [security](12-security.md).

```rust
use fornthulani_plugin_auth::prelude::*;
// prelude: ApiKeyAuth, ApiKeys, AuthRequestExt, Claims, Csrf, Jwt, JwtAuth,
//          MemoryStore, NoClaims, PasswordHasher, Provide, RateLimit,
//          RateLimiter, Session, SessionLayer, SessionStore (SqliteStore with `sqlite`)
```

## What a new app already has

`src/plugins/auth.rs` (generated) wires everything from `[auth]` and
`JWT_SECRET`:

| What | Where | Behaviour |
|---|---|---|
| Global rate limit | `RateLimit::per_minute(rate_per_minute)` | 300 requests / minute / client IP |
| Login and register limit | `.with(RateLimit::per_minute(login_rate_per_minute))` in `routes/auth.rs` | 5 / minute / IP; the 6th answers `429` with `Retry-After` |
| Password hashing | `Provide(PasswordHasher::new())` | Argon2id, read with `req.provided::<PasswordHasher>()?` |
| Token signer | `Provide(jwt)` | read with `req.jwt()?` |
| `auth::jwt()` | | the app's `Jwt` (issuer, audience, ttl from `[auth]`) |
| `auth::required()` | route middleware | `401` without a valid bearer token |
| `auth::user(req)` | in a controller | the signed-in `User` (`401` if the user was deleted) |
| `POST /login`, `POST /register`, `GET /me` | `controllers/auth.rs` | |

The generated login (constant time whether the email exists or not):

```rust
pub fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: LoginInput = req.validated()?;
    let hasher = req.provided::<PasswordHasher>()?;
    let user = User::query().where_eq("email", input.email.clone()).first()?;

    let ok = match &user {
        Some(u) => hasher.verify(&input.password, &u.password_hash),
        None => hasher.verify_dummy(&input.password), // same cost: no user enumeration
    };
    let user = user
        .filter(|_| ok)
        .ok_or_else(|| ThulaniError::Unauthorized("invalid credentials".into()))?;

    let token = req.jwt()?.issue(&user.id.unwrap_or(0).to_string(), NoClaims {})?;
    Ok(Response::json(Status::OK, &json!({
        "token": token, "token_type": "Bearer",
        "expires_in": crate::config::get().auth.token_ttl_secs,
    })))
}
```

## JWT

### `Jwt`

| Method | Default | Meaning |
|---|---|---|
| `Jwt::new(secret)` | | HS256; **fails if the secret is shorter than 32 bytes** |
| `.issuer("app")` | none | stamped on tokens and required on verify |
| `.audience("app-api")` | none | same, for `aud` |
| `.ttl(Duration)` | 15 min | lifetime of `issue` tokens |
| `.leeway(Duration)` | 30 s (max 5 min) | clock skew allowed for `exp`, `nbf`, `iat` |
| `.previous_key(old_secret)?` | | also accept tokens of the old secret (key rotation) |
| `.issue(subject, data)?` | | a token with `sub`, `exp`, `iat`, `nbf`, a fresh `jti`, plus your data |
| `.encode(&claims)?` | | sign claims you built yourself |
| `.decode::<T>(token)` | | verify; `Result<Claims<T>, JwtError>` |

Only `HS256` is accepted. `alg: none`, other algorithms, `crit` headers,
a bad signature, an expired or not-yet-valid token, a token issued in the
future and a wrong issuer or audience are all refused with `401`
(`JwtError`: `Malformed`, `UnsupportedAlgorithm`, `BadSignature`,
`Expired`, `NotYetValid`, `IssuedInFuture`, `WrongIssuer`,
`WrongAudience`, `InvalidClaims`).

### Claims with your own data

```rust
#[derive(Clone, Serialize, Deserialize)]
pub struct Role { pub role: String }

// issue
let token = req.jwt()?.issue(&user_id.to_string(), Role { role: "admin".into() })?;

// protect
router.get("/admin/stats", admin::stats).with(JwtAuth::<Role>::new(auth::jwt()));

// read
let claims = req.claims::<Role>()?;   // Claims<Role>
if claims.data.role != "admin" { return Err(ThulaniError::Forbidden("admins only".into())); }
let sub = claims.sub.as_deref();      // the user id as a string
```

`Claims<T>` fields: `sub`, `iss`, `aud`, `exp`, `nbf`, `iat`, `jti`
(all `Option` except `exp: u64`) and `data: T` (flattened into the token).
Use `NoClaims` when you only need the subject.

Keep claims small and never put secrets in them: a JWT is signed, not
encrypted, so anyone holding it can read it. For roles that change often,
prefer reading them from the database through `auth::user(req)` and a
[policy](31-reference-policies-observers.md).

### `JwtAuth`

| Constructor | Without token | With a bad token |
|---|---|---|
| `JwtAuth::<T>::new(jwt)` | `401 missing bearer token` | `401` |
| `JwtAuth::<T>::optional(jwt)` | continues; `req.claims::<T>()` is `401` | `401` |

401 answers carry `WWW-Authenticate: Bearer`.

### Request accessors (`AuthRequestExt`)

| Method | Needs | Missing middleware |
|---|---|---|
| `req.claims::<T>()` | `JwtAuth<T>` | 401 on optional routes |
| `req.jwt()` | `JwtAuth` or `Provide(jwt)` | 500 (server bug) |
| `req.provided::<T>()` | `Provide(value)` | 500 |
| `req.api_key_id()` | `ApiKeyAuth` | 500 |
| `req.session()` | `SessionLayer` | 500 |
| `req.csrf_token()` | `Csrf` | 500 |

`Provide(value)` is a middleware that attaches any shared value (a
client, a hasher, a config) to every request.

## Passwords

| Item | Meaning |
|---|---|
| `PasswordHasher::new()` | Argon2id, 19 MiB memory, 2 iterations, parallelism 1 (OWASP) |
| `PasswordHasher::with_params(memory_kib, iterations, parallelism)?` | refuses values under the OWASP minimum (7 MiB, t >= 1) |
| `.max_concurrent(n)` | at most `n` hashes at the same time (default: number of CPUs), so a login flood cannot use all memory |
| `.hash(password)?` | a PHC string (`$argon2id$v=19$...`) with a random salt |
| `.verify(password, phc)` | `bool`, constant time |
| `.verify_dummy(password)` | same cost as `verify`, for unknown users |
| `.needs_rehash(phc)` | `true` if the hash used weaker parameters: rehash after a successful login |
| `hash_password`, `verify_password`, `verify_dummy`, `needs_rehash` | the same as free functions with default parameters |

Store hashes in a column of type `hashed` (see
[chapter 24](24-model-types.md)); they are never serialised to JSON.

## API keys (service to service)

```rust
// once, in a terminal or a seeder: show the key, store only the digest
let key = ApiKeys::generate("svc");          // svc_<43 random chars>
let digest = ApiKeys::digest(&key);          // SHA-256 hex

// at startup
let keys = ApiKeys::new()
    .with_hash("billing", &digest)           // from the database or env
    .with_key("reports", &cfg.auth.api_key); // or a raw key from .env

router.group("/internal", |r| {
    r.post("/invoices", internal::invoice).with(ApiKeyAuth::new(keys.clone()));
});

// in the controller
let caller = req.api_key_id()?;              // "billing"
```

| Method | Meaning |
|---|---|
| `ApiKeyAuth::new(keys)` | reads `X-API-Key`; `401` without a valid key |
| `.header("X-Service-Key")` | another header |
| `.allow_bearer(true)` | also accept `Authorization: Bearer <key>` |
| `ApiKeys::verify(presented)` | `Option<&str>` (the key id), constant time |
| `secret_eq(a, b)` | constant-time compare for one-off secrets (webhook tokens) |

## Rate limiting

```rust
server.with_middleware(RateLimit::per_minute(300));                 // global
router.post("/login", auth::login).with(RateLimit::per_minute(5));  // one route, own counter
```

| Method | Meaning |
|---|---|
| `RateLimit::per_second(n)`, `per_minute(n)`, `per_hour(n)`, `new(n, window)` | sliding window per client IP |
| `.max_clients(n)` | memory bound (default 100 000 tracked clients; when full, new clients are refused rather than growing memory) |
| `.client_ip(ClientIp::new().trust_proxy(ip))` | read `X-Forwarded-For` **only** when the connection comes from this proxy |
| `.headers(false)` | do not send `RateLimit-*` headers |
| `RateLimiter::new(n, window)` with `.check(&key)` and `.reset(&key)` | the same limiter for your own keys (per user, per email) |

IPv6 clients are grouped by /64 and IPv4-mapped addresses are folded to
IPv4, so the limit cannot be bypassed by rotating addresses. Behind a
proxy, always configure `trust_proxy`, otherwise every client shares the
proxy's address.

## Cookies, sessions and CSRF (only for cookie-based browser apps)

A bearer-token API (the default) needs none of this. Use it only if a
browser frontend authenticates with cookies.

| Item | Defaults |
|---|---|
| `SessionLayer::new(MemoryStore::new())` or `SqliteStore::open("sessions.db")?` | cookie `__Host-sid`, `Secure`, `HttpOnly`, `SameSite=Lax`, idle timeout 2 h, absolute timeout 7 days |
| `.secure(false)` | plain-HTTP development only (cookie name becomes `sid`) |
| `.cookie_name`, `.same_site`, `.idle_timeout`, `.absolute_timeout` | |
| `req.session()?` with `get`, `insert`, `remove`, `contains`, `clear`, `regenerate`, `destroy`, `id`, `is_new` | call `regenerate()` after login (stops session fixation) |
| `Csrf::new(secret)?` | needs 32+ bytes; cookie `__Host-csrf`, header `X-CSRF-Token`, form field `_csrf`, cross-site requests blocked |
| `.exempt("/api")` | no CSRF on bearer-token or API-key routes |
| `cookie(req, "name")`, `cookie_values`, `SetCookie::new(..).apply(&mut resp)` | low-level cookies |
| `random_token()`, `ct_eq(a, b)` | 256-bit URL-safe token, constant-time compare |

Register `SessionLayer` before `Csrf`.

## Security checklist

What fornthulani does for you, and what you still decide.

Done by default:

- Strict HTTP parser, size limits and timeouts
  ([chapter 28](28-reference-http.md#serverconfig)).
- JSON errors that never leak internals (500s are only logged).
- Security headers on every response.
- SQL always parameterised; identifiers validated.
- Mass assignment limited to `FILLABLE`.
- `hashed` and `encrypted` columns hidden from JSON.
- Argon2id passwords.
- HS256 JWTs with a 32-byte minimum secret.
- Rate limits on everything and stricter limits on login.
- Secrets in `.env` (file permissions restricted), redacted in `Debug`.
- Destructive migrations refused in production without `--force`.
- Policies deny by default.

Your decisions:

1. Generate real secrets: `openssl rand -base64 32` for `JWT_SECRET`,
   `CSRF_SECRET` and `API_KEY`. Never commit `.env`.
2. Run behind HTTPS (Caddy or nginx) with HSTS
   ([chapter 18](18-deployment.md)). Set `APP_ENV=production`.
3. Configure `trust_proxy` for the proxy address.
4. Put `.with(auth::required())` and a policy on every route that is not
   public. `--owned` resources do this for you.
5. Keep `[cors] allowed_origins` to your real frontend origins.
6. Use a database user with only the rights the app needs, and no
   password inside `DATABASE_URL` in `fornthulani.toml` (use the
   environment).
7. Rotate `JWT_SECRET` with `.previous_key(old)` instead of logging
   everybody out.

Next: [Reference: jobs, queues and scheduling](30-reference-jobs.md)
