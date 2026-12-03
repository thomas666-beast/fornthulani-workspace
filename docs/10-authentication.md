# 10. Authentication

Authentication answers "who are you?". A project created with `--db`
already has login with **JWT bearer tokens**, the best fit for APIs,
mobile apps and single page apps (Vue, React).

## 10.1 How it works

```
1. POST /login {"email","password"}
       -> password checked with Argon2id
       <- {"token":"eyJ...","token_type":"Bearer","expires_in":900}

2. GET /me
   Authorization: Bearer eyJ...
       -> signature, expiry, issuer and audience checked
       <- {"id":1,"email":"demo@example.com",...}
```

The token is signed with `JWT_SECRET` (HS256). The server stores nothing
per login, so every instance of your service can check tokens without a
shared session store.

## 10.2 Logging in

`src/controllers/auth.rs` (generated):

```rust
pub fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: LoginInput = req.validated()?;
    let hasher = req.provided::<PasswordHasher>()?;
    let user = User::query().where_eq("email", input.email.clone()).first()?;

    // Same work whether the user exists or not: an attacker can not find
    // out which emails are registered by measuring the response time.
    let ok = match &user {
        Some(u) => hasher.verify(&input.password, &u.password_hash),
        None => hasher.verify_dummy(&input.password),
    };
    let user = user
        .filter(|_| ok)
        .ok_or_else(|| ThulaniError::Unauthorized("invalid credentials".into()))?;

    let token = req.jwt()?.issue(&user.id.unwrap_or(0).to_string(), NoClaims {})?;
    Ok(Response::json(Status::OK, &json!({
        "token": token,
        "token_type": "Bearer",
        "expires_in": crate::config::get().auth.token_ttl_secs,
    })))
}
```

`POST /login` is limited to 5 attempts per minute per IP
(`login_rate_per_minute`). A wrong email and a wrong password give the
same answer: `401 {"message":"unauthorized: invalid credentials"}`.

## 10.3 Protecting routes

```rust
use crate::plugins::auth;

router.get("/orders", orders::index).with(auth::required());
```

Without a valid token the controller never runs; the client gets
`401` with a `WWW-Authenticate: Bearer` header.

Inside the controller, get the user:

```rust
let user = crate::plugins::auth::user(req)?;   // User, or 401
```

or, more often, let the policy do it (chapter 11):

```rust
let user = policies::authorize_class::<Order>(req, Ability::Create)?;
```

## 10.4 Registration

The generated app has no sign-up route, because many APIs create users in
another way (an admin panel, invitations, single sign-on). Adding one takes
three small pieces.

`src/requests/register.rs` (add `pub mod register;` to `src/requests/mod.rs`):

```rust
use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterInput {
    pub email: String,
    pub password: String,
}

impl FormRequest for RegisterInput {
    fn rules() -> Rules {
        Rules::new()
            .field("email", "required|email|max:255|unique:users,email")
            .field("password", "required|string|min:12|max:128|confirmed")
    }
}
```

In `src/controllers/auth.rs` (change the ORM import to
`use fornthulani_plugin_orm::{Db, Model};`):

```rust
/// POST /register {"email","password","password_confirmation"}
pub fn register(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: crate::requests::register::RegisterInput = req.validated()?; // 422
    let hash = req.provided::<PasswordHasher>()?.hash(&input.password)?; // Argon2id
    // One transaction: the user and the welcome-email job (queued by
    // UserObserver) are saved together, or not at all.
    let user = Db::transaction(|_| {
        User::create(&json!({ "email": input.email, "password_hash": hash }))
    })?;                                         // the same email at the same moment -> 409
    Ok(user.json_response(Status::CREATED))      // password_hash is HIDDEN
}
```

In `src/routes/auth.rs`:

```rust
router
    .post("/register", auth::register)
    .with(RateLimit::per_minute(5))
    .name("register");
```

Try it:

```sh
$ curl -s localhost:8080/register -H 'Content-Type: application/json' \
    -d '{"email":"ana@example.com","password":"correct horse battery","password_confirmation":"correct horse battery"}'
{"created_at":"...","email":"ana@example.com","id":2,"updated_at":"..."}
```

The `UserObserver` then queues the `SendWelcomeEmail` job (chapters 13, 14).

## 10.5 Passwords

- Argon2id with OWASP parameters (19 MiB memory, 2 iterations). Hashing
  a password on purpose takes some time and memory; that is what makes a
  stolen database expensive to crack.
- At most a few hashes run at the same time, so a flood of login requests
  can not exhaust the server's memory.
- `hasher.needs_rehash(&phc)` tells you when stored hashes use old
  parameters; re-hash on the next successful login.
- Ask for at least 12 characters. Length beats complexity rules.

## 10.6 Token lifetime and logout

Tokens live `token_ttl_secs` (default 900 s = 15 minutes). After that the
client logs in again (or you add a refresh flow). Short tokens limit the
damage if one is stolen.

"Logout" for a stateless token means: the client deletes it. To revoke
tokens on the server before they expire, keep a deny-list of the token's
`jti` claim (for example in a table, checked in a small middleware).

Rotate the signing key without logging everybody out:

```rust
Jwt::new(new_secret.as_bytes())?.previous_key(old_secret.as_bytes())?
```

New tokens use the new key; tokens signed with the old key stay valid
until they expire.

## 10.7 Extra data in the token

```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct AppClaims { pub role: String }

let token = req.jwt()?.issue(&user_id, AppClaims { role: "admin".into() })?;

// route:      .with(JwtAuth::<AppClaims>::new(auth::jwt()))
// controller: let role = &req.claims::<AppClaims>()?.data.role;
```

Keep it small and never put secrets in a token: anyone holding it can
read the payload (it is signed, not encrypted). For permissions, prefer
loading the user and using a policy; then a change takes effect at once,
not when the token expires.

## 10.8 Other methods

The auth plugin has more, for other kinds of clients:

| Method | Use it for | Type |
|---|---|---|
| JWT bearer | SPAs, mobile apps, service-to-service | `Jwt`, `JwtAuth` |
| API keys | machine clients, webhooks, partners | `ApiKeys`, `ApiKeyAuth` (stored as SHA-256, `X-API-Key` header) |
| Cookie sessions + CSRF | a browser app on the same domain | `SessionLayer`, `Csrf` |

```rust
use fornthulani_plugin_auth::prelude::*;

// API keys for an internal service: only the hash is kept in memory
let keys = ApiKeys::new().with_key("billing-service", &cfg.auth.api_key);
router.post("/internal/invoices", internal::invoice).with(ApiKeyAuth::new(keys));
// controller: let caller = req.api_key_id()?;  // "billing-service"
```

See the [auth plugin README](../fornthulani-plugin-auth/README.md) for
sessions, CSRF and running behind a reverse proxy.

Next: [Authorization with policies](11-authorization-policies.md).
