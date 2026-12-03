<div align="center">

# 📥 fornthulani-plugin-json-body

**JSON body parsing for the [fornthulani](https://crates.io/crates/fornthulani) micro HTTP framework.**

One method, no middleware, no overhead unless you call it.

[![Crates.io](https://img.shields.io/crates/v/fornthulani-plugin-json-body.svg)](https://crates.io/crates/fornthulani-plugin-json-body)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#-license)
[![Tests](https://img.shields.io/badge/tests-3%20passing-brightgreen.svg)](#-testing)

[Install](#-install) · [Usage](#-usage) · [Behaviour](#-behaviour) · [Design](#-design)

</div>

---

## ✨ Overview

This plugin adds one method to every `Request`:

```rust
req.json::<T>() -> Result<T, ThulaniError>
```

## 📦 Install

```toml
[dependencies]
fornthulani = "0.2.0"
fornthulani-plugin-json-body = "0.2.0"
```

## 🚀 Usage

```rust
use serde::Deserialize;
use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_json_body::JsonBody;

#[derive(Deserialize)]
struct NewUser {
    name: String,
    email: String,
}

fn create_user(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: NewUser = req.json()?;
    Ok(Response::json(Status::CREATED, &input))
}
```

Register the controller the usual way:

```rust
router.post("/users", create_user);
```

Try it:

```bash
curl -X POST http://127.0.0.1:8080/users \
  -H "Content-Type: application/json" \
  -d '{"name":"ada","email":"ada@example.com"}'
```

## 🔍 Behaviour

Every failure returns `ThulaniError::BadRequest`, which the framework maps to a `400`.

| Situation | Result | Message |
|---|---|---|
| `Content-Type` is not `application/json` (`; charset=...` is accepted) | `400` | `expected Content-Type: application/json, got `<ct>`` |
| Empty body | `400` | `empty body` |
| Body is not valid JSON | `400` | `invalid json: <parse error>` |
| Anything else | `Ok(T)` | n/a |

## 🧪 Testing

```bash
cargo test
```

Three integration tests run end-to-end through the server:

- ✅ `accepts_valid_json`
- ✅ `rejects_wrong_content_type`
- ✅ `rejects_invalid_json`

> [!TIP]
> The doc-test in `src/lib.rs` is currently marked `ignore`. To validate it on every `cargo test`, change the fence from ` ```ignore ` to ` ```no_run `. The rest of the file compiles as-is.

## 🧠 Design

This crate does **not** implement `fornthulani::Middleware`.

Body parsing is a controller-side capability: it runs only when a controller asks for it with `req.json()`. Middleware is for lifecycle hooks such as auth, logging and CORS. Keeping the two separate means:

- ⚡ No runtime cost unless a handler calls `.json()`.
- 🧩 Zero changes to fornthulani core.
- 📖 About 30 lines of code you can read in a minute.

### Cargo layout

The plugin uses the `path` + `version` form in `Cargo.toml`:

```toml
fornthulani = { path = "../fornthulani", version = "0.2" }
```

Cargo uses the path when building locally and the version when publishing. This is the correct shape for a publishable crate whose library is developed in a sibling folder.

## 🔌 Companion plugins

| Crate | Purpose | Status |
|---|---|---|
| `fornthulani-plugin-json-body` | `req.json::<T>()` | ✅ **This crate** |
| `fornthulani-plugin-msgpack-body` | `req.msgpack::<T>()` | ✅ Available |
| `fornthulani-plugin-cors` | CORS middleware | ✅ Available |
| `fornthulani-plugin-auth` | Auth middleware | 🛠️ Planned |
| `fornthulani-plugin-logging` | Request/response logging | 🛠️ Planned |
| `fornthulani-plugin-multipart` | `multipart/form-data` bodies | 🛠️ Planned |
| `fornthulani-plugin-query` | Query string parsing | 🛠️ Planned |

Each plugin lives in its own repository and publishes independently. None of them touch `fornthulani/src/`.

## 📄 License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
