<div align="center">

# 📝 fornthulani-plugin-log

**Laravel-style logging for the [fornthulani](https://crates.io/crates/fornthulani) micro HTTP framework.**

One default log, named channels, and request logging middleware.

[![Crates.io](https://img.shields.io/crates/v/fornthulani-plugin-log.svg)](https://crates.io/crates/fornthulani-plugin-log)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#-license)

[Install](#-install) · [Usage](#-usage) · [Channels](#-channels) · [Formats](#-log-formats) · [Safety](#-safety)

</div>

---

## ✨ Overview

There is one default log, `app.log`, and every log call goes to it. Named channels also write to their own file, so you can follow one concern without filtering `app.log`.

- 📄 **Default log.** `info!`, `warn!`, `error!`, `debug!` and `trace!` write to `app.log`.
- 📡 **Named channels.** Each channel gets its own file, for example `auth.log` or `db.log`.
- 🌐 **HTTP request logging.** Add the `Log` middleware.
- 🧾 **Text or JSON Lines.** JSON is opt-in.
- 🛡️ **Never breaks a request.** Write failures go to stderr.

## 📦 Install

```toml
[dependencies]
fornthulani-plugin-log = "0.1.0"
```

## 🚀 Usage

### 1. Initialise once, in `main.rs`

```rust
fornthulani_plugin_log::init("storage/logs/app.log");
fornthulani_plugin_log::add_channel("auth", "storage/logs/auth.log");
fornthulani_plugin_log::add_channel("db", "storage/logs/db.log");
```

### 2. Log from anywhere

```rust
use fornthulani_plugin_log::{info, warn, error, channel};

info!("server started");
warn!("cache miss for key={}", key);
channel!("auth").info(format!("user {} logged in", user_id));
channel!("db").info(format!("query took {}ms", ms));
```

### 3. Log HTTP requests

```rust
// To app.log
server.with_middleware(Log::new());

// Or into a named channel
server.with_middleware(Log::new().channel("http"));
```

## 🗂️ Channels

### What goes where

| Destination | Receives |
|---|---|
| **`app.log`** (default) | `info!`/`warn!`/`error!`/`debug!`/`trace!` calls, the HTTP request line from the `Log` middleware, and every channel line mirrored with a `[name]` prefix |
| **Named channel** (e.g. `auth.log`) | Only its own lines, with the `[name]` prefix stripped because the filename already says it |

### Example: one request, three lines

```text
app.log:   [time]  INFO  GET /bookmarks 200 8ms id=abc ip=...
auth.log:  [time]  INFO  user 42 logged in
app.log:   [time]  INFO  [auth] user 42 logged in
```

### Channel options

```rust
add_channel("auth", path);                       // mirrors to app.log
add_channel("auth", path).mirror_to_app(false);  // isolated
```

## 🧾 Log formats

### Text (default)

```text
[2026-11-16T14:23:44Z]  INFO  message
[2026-11-16T14:23:44Z]  WARN  [auth] user logged in
[2026-11-16T14:23:44Z] ERROR  payment failed: declined
```

### JSON Lines (opt-in)

```json
{"timestamp":"...","level":"INFO","channel":"app","message":"..."}
```

### Setup variants

| Function | Format | Output |
|---|---|---|
| `init(path)` | Text | File only |
| `init_both(path, true)` | Text | File **and** stdout (handy in dev) |
| `init_json(path)` | JSON Lines | File only |

## 🛡️ Safety

- **Logging never fails a request.** If a write fails, the error goes to stderr and the request continues.
- **Silent without setup.** If `init()` was never called, log calls are no-ops.
- **Unknown channels are handled.** If `channel!()` names an unregistered channel, the line goes to `app.log` with a one-time warning on stderr.

## 🔌 Part of the fornthulani family

Use it alongside the core framework and companion plugins such as `fornthulani-plugin-json-body`, `fornthulani-plugin-cors` and `fornthulani-plugin-auth`. Each plugin lives in its own repository and publishes independently.

## 📄 License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
