# 15. Logging

Logging is ready in every project: one main log, `storage/logs/app.log`,
plus named **channels** for topics you want to follow separately
(`auth.log`, `db.log`).

## 15.1 Writing log lines

```rust
use fornthulani_plugin_log::{channel, debug, error, info, warn};

info!("order {} created", order_id);
warn!("payment provider slow: {} ms", ms);
error!("could not send invoice {}: {}", id, err);
debug!("cart = {:?}", cart);

channel!("auth").info(format!("user {user_id} logged in"));
channel!("auth").warn(format!("failed login from {ip}"));
```

Output:

```
[2026-11-18T09:12:44Z]  INFO  order 42 created
[2026-11-18T09:12:45Z]  INFO  [auth] user 7 logged in
```

Lines from a channel go to its own file **and** (with `mirror_to_app =
true`) to `app.log` with a `[name]` prefix, so `app.log` always has the
full story.

## 15.2 Request logs

The `Log` middleware (in `src/plugins/logging.rs`, on by default) writes
one line per request: method, path, duration, request id, client IP and
status.

```
[2026-11-18T09:12:44Z]  INFO  POST /orders 6ms id=4f1c... ip=127.0.0.1 -> 201
```

The request id is also sent back to the client as `X-Request-Id`. When a
user reports a problem, ask for that header and search the log for it.

## 15.3 Configuration

```toml
[logging]
app_log = "storage/logs/app.log"
to_stdout = true                 # also print to the terminal (handy in Docker)

[[logging.channels]]
name = "auth"
path = "storage/logs/auth.log"
mirror_to_app = true

[[logging.channels]]
name = "payments"                # add your own
path = "storage/logs/payments.log"
mirror_to_app = true
```

In containers, set `to_stdout = true` and let the platform collect the
output. For log tools that read JSON, change `init_both(..)` in
`src/plugins/logging.rs` to `fornthulani_plugin_log::init_json(..)`: one
JSON object per line with `timestamp`, `level`, `channel` and `message`.

## 15.4 What never to log

- passwords, tokens, API keys, `Authorization` headers
- full card numbers, IBANs, health data
- whole request bodies of login or payment routes

The framework itself follows this rule: database errors and panics are
logged on the server only, and the slow query log prints the SQL and the
duration but **not** the bound values:

```rust
// main.rs, after the database is connected
use fornthulani_plugin_orm::Db;
use std::time::Duration;

Db::log_slow_queries(Duration::from_millis(200));
// or your own handler, e.g. into the "db" channel:
Db::on_slow_query(Duration::from_millis(200), |e| {
    fornthulani_plugin_log::channel!("db").warn(format!("{} ms: {}", e.elapsed.as_millis(), e.sql));
});
```

## 15.5 Where errors go

| Source | Where |
|---|---|
| your `info!`, `error!`, ... | `app.log` (and stdout) |
| request lines | `app.log` |
| 500 errors (database down, a panic) | stderr, with the request id |
| slow queries (`Db::log_slow_queries`) | stderr |
| jobs: retries and failures | stderr and the `jobs` table (`queue:failed`) |

Next: [Using it with Vue.js (or any frontend)](16-frontend-vue.md).
