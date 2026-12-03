<div align="center">

# 🦀 fornthulani

**A from-scratch micro HTTP framework in Rust.**

JSON · MessagePack · streamed file downloads — with zero HTTP dependencies.

[![Crates.io](https://img.shields.io/crates/v/fornthulani.svg)](https://crates.io/crates/fornthulani)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#-license)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org)
[![Dependencies](https://img.shields.io/badge/HTTP%20deps-0-brightgreen.svg)](#-design)

[Install](#-install) · [Quick start](#-quick-start) · [Routing](#-routing) · [Security](#-security--production-mode) · [Plugins](#-plugins) · [Design](#-design)

</div>

---

## ✨ Why fornthulani?

- 🧩 **Plain `fn` controllers.** There are no closures and no macros, and the router is `Send + Sync` for free.
- 🛣️ **Simple routing.** It supports `:params`, route groups and named routes.
- 🏷️ **Typed status codes.** You use `Status::NOT_FOUND`, never magic numbers.
- 📦 **Multiple response types.** JSON, MessagePack and streamed files are built in.
- 🔒 **Secure by default.** It has strict parsing, hard limits, timeouts and security headers.
- 🪶 **Tiny.** The core is about 500 lines built on `std::net::TcpListener`. There is no hyper, axum, actix or tokio.
- 🔌 **Extensible.** New capabilities arrive as plugin crates, so the core stays small.

> **Why the name?** It comes from the Old Norse *forn* (ancient) and *þulani* (reciter or list). fornthulani recites responses from an ordered route table.

## 📑 Table of Contents

1. [Install](#-install)
2. [Quick start](#-quick-start)
3. [Responses](#-responses)
4. [Routing](#-routing)
5. [Route parameters](#-route-parameters)
6. [Status codes](#-status-codes)
7. [Error handling](#-error-handling)
8. [Graceful shutdown](#-graceful-shutdown)
9. [Security & production mode](#-security--production-mode)
10. [Plugins](#-plugins)
11. [Design](#-design)
12. [Project status](#-project-status)
13. [License](#-license)

---

## 📦 Install

Add this to your `Cargo.toml`:

```toml
[dependencies]
fornthulani = "0.2.0"
```

## 🚀 Quick start

```rust
use fornthulani::{Params, Request, Response, Router, Server, Status, ThulaniError};

fn hello(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::text(Status::OK, "hello, fornthulani"))
}

fn main() -> std::io::Result<()> {
    let mut router = Router::new();
    router.get("/hello", hello);
    Server::new(router).run_blocking("127.0.0.1:8080")
}
```

Try it:

```bash
curl http://127.0.0.1:8080/hello
# hello, fornthulani
```

## 📨 Responses

### JSON

```rust
use serde::Serialize;
use fornthulani::{Params, Request, Response, Status, ThulaniError};

#[derive(Serialize)]
struct User {
    id: u32,
    name: &'static str,
}

fn show(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let id: u32 = params.require("id")?.parse().unwrap_or(0);
    Ok(Response::json(Status::OK, &User { id, name: "ada" }))
}
```

The response sends `Content-Type: application/json`.

### MessagePack

```rust
fn show(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::msgpack(Status::OK, &User { id: 7, name: "ada" }))
}
```

The response sends `Content-Type: application/msgpack`. It uses named-field encoding, so struct field names survive the round trip.

### File download (streamed)

```rust
use fornthulani::{Body, FileStream, Params, Request, ThulaniError};

fn download(_: &Request, params: &Params) -> Result<Body, ThulaniError> {
    let name = params.require("name")?;
    Ok(Body::Stream(FileStream::open_within("./files", name)?))
}

router.stream_get("/files/:name", download);
```

> [!WARNING]
> `open_within()` refuses `..`, absolute paths and symlinks that leave the directory.
> **Never** call `FileStream::open()` with a path built from user input.

Files stream from disk and are never loaded fully into memory. The response sets `Content-Type` from the extension, plus `Content-Length` and `Content-Disposition: attachment; filename="report.pdf"`.

## 🛣️ Routing

| Registration | Matches |
|---|---|
| `router.get("/users", list)` | `GET /users` |
| `router.get("/users/:id", show)` | `GET /users/42` |
| `router.post("/users", create)` | `POST /users` |
| `router.put("/users/:id", update)` | `PUT /users/42` |
| `router.delete("/users/:id", destroy)` | `DELETE /users/42` |

- Using the wrong method on an existing path returns **405 Method Not Allowed**.
- An unknown path returns **404 Not Found**.

### Route groups

```rust
router.group("/api/v1", |r| {
    r.get("/users", list_users);
    r.post("/users", create_user);
});
```

### Named routes

```rust
router.get("/users/:id", show_user).name("user_show");
let path = router.path_for("user_show"); // Some("/users/:id")
```

## 🎯 Route parameters

Segments that start with `:` capture the matching URL segment.

```rust
fn show(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let id = params.require("id")?;   // 500 if the param is missing
    let x  = params.get("x");         // Option<&str>
    Ok(Response::text(Status::OK, id))
}

router.get("/users/:id", show);
```

| Method | Returns |
|---|---|
| `Params::require` | `Result<&str, ThulaniError>` |
| `Params::get` | `Option<&str>` |
| `Params::parse::<T>("id")` | Typed parse of a param |

## 🏷️ Status codes

Named constants, with no magic numbers anywhere:

`OK` · `CREATED` · `NO_CONTENT` · `BAD_REQUEST` · `UNAUTHORIZED` · `FORBIDDEN` · `NOT_FOUND` · `METHOD_NOT_ALLOWED` · `CONFLICT` · `UNPROCESSABLE_ENTITY` · `INTERNAL_SERVER_ERROR`

## 🚨 Error handling

Return `Err(ThulaniError)` from a controller. The framework maps it to the right status code and body.

```rust
fn show(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let id = params.require("id")?;
    if id == "0" {
        return Err(ThulaniError::NotFound("no user 0".into()));
    }
    Ok(Response::text(Status::OK, id))
}
```

| Error | HTTP status |
|---|---|
| `ThulaniError::NotFound` | 404 |
| `ThulaniError::MethodNotAllowed` | 405 |
| `ThulaniError::BadRequest` | 400 |
| `ThulaniError::Internal` | 500 |
| `ThulaniError::Io` | 500 |

## 🛑 Graceful shutdown

```rust
use fornthulani::{Router, Server};

fn main() -> std::io::Result<()> {
    let mut router = Router::new();
    // ... register routes ...

    let (handle, join) = Server::new(router).spawn("127.0.0.1:8080")?;

    // ... run for a while ...

    handle.shutdown();
    join.join().unwrap();
    Ok(())
}
```

`ServerHandle::shutdown` stops the accept loop. In-flight requests on spawned threads finish on their own, and the listening socket is released as soon as the loop returns.

## 🔒 Security & production mode

`Server::new(router)` is secure by default.

<details>
<summary><b>See everything enforced out of the box</b></summary>

| Area | Protection |
|---|---|
| **Size limits** | The request line is limited to 8 KiB (`414`). The header section is limited to 16 KiB and 64 fields (`431`). The body is limited to 1 MiB (`413`), decided from `Content-Length` *before* reading. |
| **Timeouts** | The head has a 10 s total deadline and the body has 30 s (`408`). This stops slowloris attacks. |
| **Connections** | At most 1024 connections. Extra ones get an immediate `503`. |
| **Strict parsing** | CRLF only, no obsolete line folding, no control characters in headers, one `Host`, one numeric `Content-Length`. `Transfer-Encoding` is refused (`501`). `Content-Length` plus `Transfer-Encoding` together is a `400`, which blocks request-smuggling shapes. |
| **Canonical paths** | Paths are percent-decoded once and `//` is collapsed. `.`, `..`, `%2F`, `%5C` and control characters are rejected. Middleware and the router see the same string, and routing is case-sensitive. |
| **Panic safety** | A panicking controller or middleware returns a `500`, not a dead connection. |
| **Error hygiene** | Handler and IO errors are logged to stderr and never sent to the client. |
| **Header sanitising** | CR/LF/NUL are stripped. Bad names and `Content-Length`/`Transfer-Encoding`/`Connection` are dropped. Filenames in `Content-Disposition` are escaped. |
| **Security headers** | Every response, including 404s and parse errors, carries `X-Content-Type-Options`, `Referrer-Policy`, `X-Frame-Options`, `Cross-Origin-Resource-Policy` and `X-Request-Id`. |

</details>

### Tuning

```rust
let cfg = ServerConfig::default()
    .max_body_bytes(64 * 1024)
    .header_timeout(Duration::from_secs(5))
    .max_connections(256);

Server::with_config(router, cfg)
```

### Production API mode (JSON-only)

```rust
Server::api(router) // == with_config(router, ServerConfig::production())
```

- Every error is `{"message": "..."}`, including parse errors, 404s and 405s.
- It sets `Cache-Control: no-store` and `Content-Security-Policy: default-src 'none'; frame-ancestors 'none'`, unless a handler sets them.

> [!IMPORTANT]
> fornthulani speaks **plain HTTP**. Run it behind a TLS-terminating reverse proxy (nginx, Caddy or a cloud load balancer), bind to a private address, and let the proxy add HSTS. `X-Forwarded-*` headers are not interpreted.

### Per-request data

```rust
req.extensions.insert(AuthUser { id: 7 });      // in a middleware
let user = req.extensions.get::<AuthUser>();     // in a controller
```

Other request helpers: `req.query()`, `req.query_param("x")`, `req.media_type()`, `req.bearer_token()`, `req.remote_addr` and `req.id`.

**Not included in core** (use a proxy or a plugin): TLS, rate limiting, authentication, CSRF protection. CSRF protection isn't needed for token-in-header APIs.

## 🔌 Plugins

New capability arrives as plugin crates. The core only changes for security and protocol correctness.

```rust
// JSON body (fornthulani-plugin-json-body)
use fornthulani_plugin_json_body::JsonBody;
let input: NewUser = req.json()?;

// MessagePack body (fornthulani-plugin-msgpack-body)
use fornthulani_plugin_msgpack_body::MsgPackBody;
let input: NewUser = req.msgpack()?;

// Validation, Laravel-style (fornthulani-plugin-validate)
use fornthulani_plugin_validate::ValidateExt;
let data = req.validate([("email", "required|email|unique:users,email")])?;

// ORM, Eloquent-style (fornthulani-plugin-orm)
let post = Post::create(&input)?;
let page = Post::query().where_eq("published", true).latest().paginate(1, 20)?;
```

### Middleware

Implement `fornthulani::Middleware` and attach it globally or per route:

```rust
// Every request
let server = Server::new(router)
    .with_middleware(LoggingMiddleware)
    .with_middleware(CorsMiddleware::permissive());

// A single route
router.get("/admin", admin_dashboard).with(AuthMiddleware::new());
```

- `before` runs ahead of the controller. `Ok(None)` continues, `Ok(Some(resp))` short-circuits, and `Err(e)` rejects.
- `after` runs in reverse order and can mutate the response. It runs only for middleware whose `before` ran, so a rejected request unwinds exactly the middleware that were entered.

### Project-local plugins

Local plugins live in `src/plugins/`. Generate one with:

```bash
fornthulani generate plugin <name>
```

### Official companion crates

Each crate lives in its own repository.

| Crate | Purpose |
|---|---|
| `fornthulani-gen` | Project generator (binary: `fornthulani`) |
| `fornthulani-plugin-json-body` | JSON body parsing |
| `fornthulani-plugin-msgpack-body` | MessagePack body parsing |
| `fornthulani-plugin-cors` | CORS middleware |
| `fornthulani-plugin-validate` | Laravel-style validation |
| `fornthulani-plugin-orm` | Eloquent-style models and migrations (SQLite, PostgreSQL, MySQL/MariaDB) |
| `fornthulani-plugin-auth` | Passwords, JWT, API keys, rate limiting, CSRF |
| `fornthulani-plugin-jobs` | Background jobs and scheduling |
| `fornthulani-plugin-log` | `app.log` and named channels |

## 🧠 Design

### Bodies are plugin territory

The core reads the body (bounded, with a deadline) but does not interpret it. Plugins decode it.

### `fn` controllers, not closures

```rust
pub type Controller = fn(&Request, &Params) -> Result<Response, ThulaniError>;
```

Routes hold data and controllers hold logic. Because controllers are `fn` pointers, the router is `Send + Sync` for free, and registration is one line per route:

```rust
router.get("/users/:id", UserController::show);
```

If a controller needs state, it wraps it in a `static` or reads it from the request.

### No HTTP dependencies

The HTTP/1.1 request line and headers are parsed directly from `std::net::TcpStream` in `src/request.rs`. There is no hyper, axum, actix or tokio in the dependency tree.

### Small

The core is about 500 lines:

```text
src/
├── controller.rs   # the Controller type
├── error.rs        # ThulaniError + status mapping
├── middleware.rs   # the Middleware trait
├── request.rs      # HTTP request parser
├── response.rs     # Response / FileStream / Body
├── route.rs        # the Route builder returned by router.get
├── router.rs       # Router + Params + dispatch
├── server.rs       # Server + ServerHandle + connection loop
├── status.rs       # Status constants
└── lib.rs          # re-exports
```

> *Every addition must earn its lines.*

## 🗺️ Project status

**v0.2.0** adds hardened request handling, production API mode, and the validation and ORM plugins. See the [CHANGELOG](CHANGELOG.md).

**Planned as plugins, not core:**

- [ ] Cookie helpers
- [ ] Multipart (form-data) upload parsing

## 📄 License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
