# 20. Writing plugins

In fornthulani, everything around your controllers is a **plugin**:
logging, CORS, auth, JSON bodies, rate limits. A plugin is simply a
struct that implements the `Middleware` trait. You can write one for
your project in a few minutes, or publish one as a crate for others.

## 20.1 The Middleware trait

```rust
pub trait Middleware: Send + Sync + 'static {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        Ok(None)
    }
    fn after(&self, req: &Request, resp: &mut Response) {}
}
```

| `before` returns | What happens |
|---|---|
| `Ok(None)` | continue to the next middleware and the controller |
| `Ok(Some(resp))` | stop here and send `resp` (for example a cached answer) |
| `Err(e)` | stop here and answer with the error (`401`, `400`, ...) |

`after` runs once the controller has answered, in reverse order, and can
change the response (add headers, for example).

Order:

```
request -> log.before -> cors.before -> auth.before -> controller
response <- log.after <- cors.after  <- auth.after  <-
```

## 20.2 A plugin for your project: `g plugin`

```bash
$ fornthulani g plugin TenantFromHeader
added plugin tenant_from_header
```

This creates `src/plugins/tenant_from_header.rs` with an empty
middleware and adds it to `src/plugins/mod.rs`. Fill it in. This one
reads the tenant from a header, checks it strictly, and makes it
available to controllers:

```rust
// src/plugins/tenant_from_header.rs
use fornthulani::{Middleware, Request, Response, ThulaniError};

#[derive(Debug, Clone)]
pub struct Tenant(pub String);

pub struct TenantFromHeader;

impl Middleware for TenantFromHeader {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        let raw = req.header("x-tenant").unwrap_or("").to_string();
        // Security first: accept only what you expect (an allow-list).
        let ok = !raw.is_empty()
            && raw.len() <= 32
            && raw.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !ok {
            return Err(ThulaniError::BadRequest("missing or invalid X-Tenant header".into()));
        }
        req.extensions.insert(Tenant(raw));   // share it with the controller
        Ok(None)
    }

    fn after(&self, req: &Request, resp: &mut Response) {
        if let Some(t) = req.extensions.get::<Tenant>() {
            resp.extra_headers.push(("X-Tenant".into(), t.0.clone()));
        }
    }
}
```

Use it in a controller:

```rust
use crate::plugins::tenant_from_header::Tenant;

pub fn dashboard(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let tenant = req
        .extensions
        .get::<Tenant>()
        .ok_or_else(|| ThulaniError::Internal("TenantFromHeader is not installed".into()))?;
    Ok(Response::json(Status::OK, &json!({ "tenant": tenant.0 })))
}
```

## 20.3 Turning a plugin on

For **one route** (or a few):

```rust
// src/routes/dashboard.rs
router.get("/dashboard", dashboard::dashboard).with(TenantFromHeader);
```

For **every route**, add it in `src/plugins/mod.rs`:

```rust
pub fn register(server: Server, jwt: Jwt) -> Server {
    logging::init_from_server(&server);
    let server = server.with_middleware(logging::middleware());
    let server = cors::apply(server, crate::config::get());
    let server = server.with_middleware(tenant_from_header::TenantFromHeader);
    auth::init_from_server(server, jwt)
}
```

Keep logging first, so even rejected requests are logged, and CORS
early, so the browser gets CORS headers on errors too.

## 20.4 Sharing a service with controllers: `Provide`

Controllers are plain functions, so they cannot capture variables.
`Provide` puts a value into every request, and `req.provided::<T>()`
reads it back:

```rust
use fornthulani_plugin_auth::prelude::*;   // Provide, AuthRequestExt

#[derive(Clone)]
pub struct Mailer { pub from: String }

// src/plugins/mod.rs
let server = server.with_middleware(Provide(Mailer { from: "shop@example.com".into() }));

// any controller
let mailer = req.provided::<Mailer>()?;   // 500 with a clear message if you forgot Provide
```

The value is cloned for every request, so wrap heavy things in `Arc`.
This is how the generated app shares the `Jwt` signer and the
`PasswordHasher`.

## 20.5 Rules for safe plugins

- **Validate everything** from headers, query strings and bodies with an
  allow-list, and limit lengths.
- **Fail closed**: if something is missing or wrong, return an error.
  Never continue "as anonymous" by mistake.
- **No secrets in errors**: error messages go to the client.
- **Constant time** for comparing secrets (`fornthulani_plugin_auth::secret_eq`).
- **No panics**: return `Err(..)` instead. A panic becomes a `500` and is
  logged, but it is still a bug.
- **Keep `before` fast**: it runs on every request. Move slow work into
  jobs.

## 20.6 A publishable plugin crate: `g package`

To share a plugin between projects or on crates.io:

```bash
$ fornthulani g package tenant
created fornthulani-plugin-tenant

$ cd fornthulani-plugin-tenant
$ cargo test
```

You get a complete crate (edition 2024):

```
fornthulani-plugin-tenant/
  Cargo.toml            # name, licenses, keywords, fornthulani dependency
  README.md             # install, use, testing, publishing
  LICENSE-MIT
  LICENSE-APACHE
  src/lib.rs            # the Tenant middleware + a unit test
  tests/integration.rs  # 3 tests that start a real server
```

Use it from an app:

```toml
[dependencies]
fornthulani-plugin-tenant = { path = "../fornthulani-plugin-tenant" }
```

```rust
server.with_middleware(fornthulani_plugin_tenant::Tenant::new())
```

When it is ready:

```bash
cargo publish --dry-run
cargo publish
```

The `--fornthulani-version 0.2` option makes the crate depend on the
published fornthulani instead of a local path.

## 20.7 The official plugins

Read their source to learn more: each one is small and well commented.

| Crate | What it shows |
|---|---|
| `fornthulani-plugin-log` | `before` + `after`, timing a request |
| `fornthulani-plugin-cors` | short-circuiting with `Ok(Some(resp))` (preflight) |
| `fornthulani-plugin-json-body` | rejecting with `Err(..)` (415, 400) |
| `fornthulani-plugin-auth` | `Provide`, extension traits on `Request` |
| `fornthulani-plugin-policy` | a plugin that is a library, not a middleware |

Next: [Troubleshooting](21-troubleshooting.md).
