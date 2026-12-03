# 21. Troubleshooting

Find the message you see, then the fix. Most problems are a missing
setting or a step that was skipped.

First, two habits that solve most problems:

1. **Read the terminal.** Server-side details (database errors, panics)
   are printed there, never sent to the client.
2. **Use the request id.** Every response has an `X-Request-Id` header.
   Search for it in `storage/logs/app.log` and in the terminal.

## 21.1 Startup

| You see | Why | Fix |
|---|---|---|
| `JWT_SECRET must be at least 32 bytes (see .env)` | the secret is empty or short | `openssl rand -base64 32`, put it in `.env` as `JWT_SECRET=...` |
| `DATABASE_URL still has the example password` | production mode with the sample URL | set a real password in `DATABASE_URL` |
| ``this app was built for `sqlite`, but the config says `mysql` `` | the driver is chosen at build time | change `driver`, or enable the right ORM feature in `Cargo.toml` and update `src/db.rs` (chapter 8) |
| `DATABASE_URL is not set (see .env)` | no URL for the database | copy `.env.example` to `.env` and fill it in |
| `Address already in use` | another program uses the port | `PORT=9000 cargo run`, or stop the other program |
| `cannot load configuration: ...` | a typo in `fornthulani.toml` | the message shows the line; check quotes and `[sections]` |
| ``[logging] cannot open `storage/logs/app.log` `` | the folder is missing or not writable | `mkdir -p storage/logs`; in Docker, `chown` it to the app user |
| `Access denied for user` / `password authentication failed` | wrong database user or password | test with `mysql -u ...` or `psql ...` using the same URL |

## 21.2 Requests

| Status / message | Why | Fix |
|---|---|---|
| `401` | no token, wrong token or expired token | log in again; send `Authorization: Bearer <token>` |
| `403` | the policy said no, or the method is not written (denied by default) | check the policy in `src/policies/` (chapter 11) |
| `404 not found` on a route you just added | the route is not registered | is `pub mod` in `routes/mod.rs` and is `register(..)` called? Restart the server |
| `404` for a record you can see in the database | `DenyAsNotFound` policy, or soft-deleted row | check the policy, or use `with_trashed()` |
| `405 method not allowed` | the path exists, but not for this method | check `GET`/`POST`/`PUT`/`PATCH`/`DELETE` |
| `415 unsupported media type` | the body is not sent as JSON | add `Content-Type: application/json` |
| `400 bad request: empty body` | `POST`/`PUT` without a body | send `{}` at least |
| `413 payload too large` | body above `max_body_bytes` | raise `[server] max_body_bytes`, or upload big files elsewhere |
| `422` with `errors` | validation failed (or an observer rejected the change) | show `errors.<field>[0]` to the user (chapter 7, 13) |
| `409 the request conflicts with existing data` | a unique or foreign key constraint | e.g. the email is already taken; add a `unique:` rule for a nicer 422 |
| `429 too many requests` | rate limit (login is limited by default) | wait, or raise `login_rate_per_minute` in `[auth]` |
| `500 Internal Server Error` | a bug or a database problem | read the terminal for the request id; it shows the real error |
| `500` and `... is not installed on this route` (terminal) | `req.provided::<T>()` or `req.jwt()` without the middleware | add `Provide(..)` or the auth plugin (chapter 20) |

## 21.3 Browser and frontend

| Problem | Fix |
|---|---|
| `blocked by CORS policy` in the browser console | add your frontend address to `[cors] allowed_origins` (exact scheme, host and port), then restart |
| works in curl, not in the browser | it is CORS: curl does not check it |
| the token is not sent | the axios interceptor must set `Authorization: Bearer ...` (chapter 16) |
| logged out after 15 minutes | that is the token lifetime; raise `token_ttl_secs` carefully, or log in again on `401` |

## 21.4 Database and migrations

| Problem | Fix |
|---|---|
| `no such table` / `doesn't exist` | run `cargo run -- migrate` |
| a new column is missing | write a new migration; never edit one that already ran (chapter 9) |
| ``refusing `migrate:fresh` in production`` | correct: it deletes everything. Add `--force` only if you really mean it |
| a failed migration on MySQL left half the changes | MySQL/MariaDB cannot roll back `CREATE`/`ALTER`; fix by hand, keep migrations small |
| `invalid query parameter` (400) | a column name from the client is not allowed; use an allow-list for sorting and filters |
| slow requests | `Db::log_slow_queries(..)` (chapter 15), add indexes, use `with(..)` for relations |

## 21.5 Jobs and the scheduler

| Problem | Fix |
|---|---|
| jobs stay `pending` | the worker is not running: `cargo run -- queue:work` |
| still pending with a worker | the queue is paused (`queue:resume <name>`) or the worker was started with `--queues` that does not include it |
| ``no handler registered for job `...` `` | add `jobs::register::<YourJob>()` in `src/jobs/mod.rs` |
| the job fails again and again | `cargo run -- queue:failed` shows the error; fix it, then `queue:retry <id>` |
| scheduled tasks run twice | more than one scheduler is running; keep exactly one |
| scheduled tasks never run | `schedule:run` must be called every minute (cron or a loop, chapter 18) |
| a job runs although the request failed | dispatch inside `Db::transaction` so both commit or roll back together (chapter 14) |

## 21.6 Build

| Problem | Fix |
|---|---|
| `edition 2024 is unstable` / `requires rustc 1.89` | `rustup update stable` |
| a very slow first build | normal: it compiles every dependency once. Later builds are fast |
| linker errors on Linux | `sudo apt install build-essential pkg-config` |
| `use of undeclared crate fornthulani_plugin_...` | add the crate to `[dependencies]` in `Cargo.toml` |

## 21.7 Still stuck

- Run the smoke test: `./curl.sh` shows which part fails.
- Start fresh in a test project: `fornthulani new test-app` and compare.
- Report security problems privately (see `SECURITY.md`), never in a
  public issue.

Next: [Coming from Laravel](22-laravel-cheatsheet.md).
