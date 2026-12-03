<div align="center">

# 🌐 fornthulani-plugin-cors

**CORS middleware for the [fornthulani](https://crates.io/crates/fornthulani) micro HTTP framework.**

Handles `Access-Control-*` headers, preflight `OPTIONS` requests and origin allow-listing.
It is a plugin, with zero changes to core.

[![Crates.io](https://img.shields.io/crates/v/fornthulani-plugin-cors.svg)](https://crates.io/crates/fornthulani-plugin-cors)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#-license)
[![Tests](https://img.shields.io/badge/tests-3%20passing-brightgreen.svg)](#-testing)

[Install](#-install) · [Usage](#-usage) · [Behaviour](#-behaviour) · [Limitations](#-limitations) · [Design](#-design)

</div>

---

## ✨ Features

- 🚦 **Preflight handling.** `OPTIONS` requests are answered directly with `204`, before any controller runs.
- 📋 **Origin allow-listing.** Unknown origins are rejected with `403`.
- 🔑 **Credentials support.** Opt in with `.allow_credentials(true)`.
- 🧩 **Zero core changes.** It is built purely on `fornthulani::Middleware`.

## 📦 Install

```toml
[dependencies]
fornthulani = "0.2.0"
fornthulani-plugin-cors = "0.2.0"
```

## 🚀 Usage

```rust
use fornthulani::{Router, Server};
use fornthulani_plugin_cors::Cors;

// Any origin
let server = Server::new(router).with_middleware(Cors::permissive());

// Allow-list
let server = Server::new(router)
    .with_middleware(Cors::restricted(["[https://example.com](https://example.com)", "[https://app.example.com](https://app.example.com)"]));

// With cookies / Authorization
let server = Server::new(router)
    .with_middleware(
        Cors::restricted(["[https://example.com](https://example.com)"]).allow_credentials(true),
    );
```

| Constructor | Use when |
|---|---|
| `Cors::permissive()` | Any origin may call your API (public APIs, local development). |
| `Cors::restricted([...])` | Only the listed origins may call your API. |
| `.allow_credentials(true)` | Browsers must send cookies or `Authorization`. Pair it with `restricted`. |

## 🔍 Behaviour

| Request | Result |
|---|---|
| `OPTIONS` + **allowed** `Origin` | `204 No Content` with `Allow-Origin`, `Allow-Methods`, `Allow-Headers` and `Max-Age`. It adds `Allow-Credentials` if enabled. |
| `OPTIONS` + **disallowed** `Origin` | `403 Forbidden` |
| `GET`/`POST`/… + **allowed** `Origin` | The controller's response, plus `Allow-Origin`, `Allow-Methods`, `Allow-Headers` and `Expose-Headers`. It adds `Allow-Credentials` if enabled. |
| `GET`/`POST`/… + **disallowed** `Origin` | `403 Forbidden`, *before the controller runs* |
| **No** `Origin` header (curl, server-to-server) | Passes through unchanged |

> Every header in the table is prefixed `Access-Control-`.

## 🧪 Testing

```bash
cargo test
```

Three integration tests run end-to-end through the server:

- ✅ `permissive_allows_any_origin`
- ✅ `preflight_returns_204_with_headers`
- ✅ `restricted_rejects_unknown_origin`

The doc-test in `src/lib.rs` is compiled (`no_run`).

## 🧠 Design

This is the first plugin built on `fornthulani::Middleware` with the short-circuit capability added in fornthulani 0.1.

- `Middleware::before` returns `Result<Option<Response>, ThulaniError>`, so CORS can answer an `OPTIONS` preflight directly with `204`.
- `Middleware::after` receives `&Request`, so CORS can echo the request's origin in `Access-Control-Allow-Origin`.

The implementation deliberately emits a narrow set of headers:

`Allow-Origin` · `Allow-Methods` · `Allow-Headers` · `Allow-Credentials` · `Expose-Headers` · `Max-Age`

## ⚠️ Limitations

Out of scope for a micro framework:

- [ ] `Vary: Origin`. This is recommended whenever you don't use `*`, so put a cache-aware proxy in front with care.
- [ ] `Access-Control-Allow-Private-Network`
- [ ] Wildcard subdomain matching (for example `https://*.example.com`)

> [!NOTE]
> Without `Vary: Origin`, a shared cache can serve a response carrying one origin's `Allow-Origin` header to a different origin. If you use `Cors::restricted` behind a CDN or caching proxy, have the proxy add `Vary: Origin`.

## 🔌 Companion plugins

| Crate | Purpose | Status |
|---|---|---|
| `fornthulani-plugin-json-body` | `req.json::<T>()` | ✅ Available |
| `fornthulani-plugin-msgpack-body` | `req.msgpack::<T>()` | ✅ Available |
| `fornthulani-plugin-cors` | CORS middleware | ✅ **This crate** |
| `fornthulani-plugin-auth` | API keys, JWT | 🛠️ Planned |
| `fornthulani-plugin-logging` | Request/response logging | 🛠️ Planned |
| `fornthulani-plugin-ratelimit` | Per-IP throttling | 🛠️ Planned |
| `fornthulani-plugin-compress` | gzip | 🛠️ Planned |
| `fornthulani-plugin-multipart` | `multipart/form-data` bodies | 🛠️ Planned |

Each plugin lives in its own repository and publishes independently. None of them touch `fornthulani/src/`.

## 📄 License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
