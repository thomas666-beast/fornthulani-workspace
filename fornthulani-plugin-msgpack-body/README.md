<div align="center">

# 📦 fornthulani-plugin-msgpack-body

**MessagePack body parsing for the [fornthulani](https://crates.io/crates/fornthulani) micro HTTP framework.**

One method, no middleware, no overhead unless you call it.

[![Crates.io](https://img.shields.io/crates/v/fornthulani-plugin-msgpack-body.svg)](https://crates.io/crates/fornthulani-plugin-msgpack-body)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#-license)
[![Tests](https://img.shields.io/badge/tests-3%20passing-brightgreen.svg)](#-testing)

[Install](#-install) · [Usage](#-usage) · [Behaviour](#-behaviour) · [Design](#-design)

</div>

---

## ✨ Overview

This plugin adds one method to every `Request`:

```rust
req.msgpack::<T>() -> Result<T, ThulaniError>
```

It is the MessagePack sibling of [`fornthulani-plugin-json-body`](https://crates.io/crates/fornthulani-plugin-json-body).

## 📦 Install

```toml
[dependencies]
fornthulani = "0.2"
fornthulani-plugin-msgpack-body = "0.1"
```

## 🚀 Usage

```rust
use serde::Deserialize;
use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_msgpack_body::MsgPackBody;

#[derive(Deserialize)]
struct NewUser {
    name: String,
    email: String,
}

fn create_user(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: NewUser = req.msgpack()?;
    Ok(Response::json(Status::CREATED, &input))
}
```

Register the controller the usual way:

```rust
router.post("/users", create_user);
```

## 🔍 Behaviour

Every failure returns `ThulaniError::BadRequest`, which the framework maps to a `400`.

| Situation | Result | Message |
|---|---|---|
| `Content-Type` is neither `application/msgpack` nor `application/x-msgpack` | `400` | `expected Content-Type: application/msgpack, got `<ct>`` |
| Empty body | `400` | `empty body` |
| Body is not valid MessagePack | `400` | `invalid msgpack: <parse error>` |
| Anything else | `Ok(T)` | n/a |

## 🧪 Testing

```bash
cargo test
```

Three integration tests run end-to-end through the server:

- ✅ `accepts_valid_msgpack`
- ✅ `rejects_wrong_content_type`
- ✅ `rejects_invalid_msgpack`

The doc-test in `src/lib.rs` is compiled (`no_run`), so the usage pattern above is validated on every `cargo test`.

## 🧠 Design

Like its JSON sibling, this crate does **not** implement `fornthulani::Middleware`.

Body parsing is a controller-side capability: it runs only when a controller asks for it with `req.msgpack()`. Middleware is for lifecycle hooks such as auth, logging and CORS. Keeping the two separate means:

- ⚡ No runtime cost unless a handler calls `.msgpack()`.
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
| `fornthulani-plugin-json-body` | `req.json::<T>()` | ✅ Available |
| `fornthulani-plugin-msgpack-body` | `req.msgpack::<T>()` | ✅ **This crate** |
| `fornthulani-plugin-cors` | CORS middleware | ✅ Available |
| `fornthulani-plugin-log` | Request and app logging | ✅ Available |
| `fornthulani-plugin-auth` | Auth middleware | 🛠️ Planned |
| `fornthulani-plugin-multipart` | `multipart/form-data` bodies | 🛠️ Planned |
| `fornthulani-plugin-query` | Query string parsing | 🛠️ Planned |

Each plugin lives in its own repository and publishes independently. None of them touch `fornthulani/src/`.

## 📄 License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
