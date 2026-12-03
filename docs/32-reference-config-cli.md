# 32. Reference: configuration and commands

Every setting, every environment variable and every command in one place.
Guided introduction: [configuration](04-configuration.md).

## Where settings come from

From strongest to weakest:

1. real environment variables (`PORT=9000 cargo run`)
2. `.env` in the project folder (secrets; gitignored; created by
   `fornthulani new` with restricted file permissions)
3. `fornthulani.toml` (everything that is not secret; committed)
4. built-in defaults

The configuration is read once, at startup, by `src/config.rs`
(`config::get()` anywhere in your code). Secrets are redacted when the
config is printed with `{:?}`.

The app refuses to start when:

- `JWT_SECRET` is shorter than 32 bytes:
  `fatal: cannot load configuration: JWT_SECRET must be at least 32 bytes (see .env)`
- in production, `DATABASE_URL` still contains the example password
  (`:secret@`)
- `fornthulani.toml` has a syntax error or a value of the wrong type
  (the TOML error message names the line)

## `fornthulani.toml`

### `[server]`

| Key | Default | Env | Meaning |
|---|---|---|---|
| `host` | `"127.0.0.1"` | `HOST` | `0.0.0.0` in a container |
| `port` | `8080` | `PORT` | |
| `production` | `false` | `APP_ENV=production` (or `prod`) | production presets, destructive commands need `--force` |
| `max_body_bytes` | `1048576` (1 MiB) | | larger bodies get `413` before they are read |

### `[logging]`

| Key | Default | Env | Meaning |
|---|---|---|---|
| `app_log` | `"storage/logs/app.log"` | `LOGGING_APP_LOG` | main log file |
| `to_stdout` | `true` | | also print to the terminal (keep it for Docker / systemd) |
| `[[logging.channels]]` | | | one block per extra log file |
| `name` | | | `channel!("auth").info(..)` |
| `path` | | | e.g. `storage/logs/auth.log` |
| `mirror_to_app` | | | also copy the lines to `app_log` |

In code: `info!`, `warn!`, `error!`, `debug!`, `trace!` (main log) and
`channel!("name").info(String)` (from `fornthulani_plugin_log`). Every
request is logged with method, path, duration, request id, client IP and
status.
Never log passwords, tokens or full request bodies.

### `[cors]`

| Key | Default | Env | Meaning |
|---|---|---|---|
| `allowed_origins` | `[]` (off) | `CORS_ALLOWED_ORIGINS=a,b` | browser origins allowed to call the API; `["*"]` = any, without credentials |

### `[database]`

| Key | Default | Env | Meaning |
|---|---|---|---|
| `driver` | `"sqlite"` | `DATABASE_DRIVER` | `sqlite`, `postgres` or `mysql` (MySQL 8+, MariaDB 10.5+) |
| `url` | `"app.db"` | `DATABASE_URL` | SQLite file, or `postgres://user:pass@host/db`, `mysql://user:pass@host/db` |
| `max_connections` | `10` | | pool size (Postgres / MySQL) |
| `statement_timeout_ms` | `5000` | | slow queries are stopped |

Put a database password only in the environment (`DATABASE_URL` in
`.env` or the real environment), never in `fornthulani.toml`.

### `[auth]`

| Key | Default | Env | Meaning |
|---|---|---|---|
| `issuer` | `"app"` | | JWT `iss` |
| `audience` | `"app-api"` | | JWT `aud` |
| `token_ttl_secs` | `900` (15 min) | | token lifetime, `expires_in` of `/login` |
| `rate_per_minute` | `300` | | global limit per client IP |
| `login_rate_per_minute` | `5` | | `/login` and `/register` per IP |
| (secret) | | `JWT_SECRET` | 32+ bytes, signs tokens |
| (secret) | | `CSRF_SECRET` | 32+ bytes, only for cookie-based apps |
| (secret) | | `API_KEY` | a key for `ApiKeyAuth` between services |

Generate secrets with `openssl rand -base64 32`.

### `[jobs]`

See the table in [chapter 30](30-reference-jobs.md#jobs-configuration).
Every key also reads `JOBS_<KEY>` (for example `JOBS_MAX_CONCURRENCY=8`).

### Adding your own setting

1. Add the field to the struct in `src/config.rs` (with a default in
   `impl Default`).
2. Add it to `fornthulani.toml`.
3. Optionally read an environment variable in `apply_env()`.
4. Use it: `crate::config::get().mail.from_address`.

## Environment variables

| Variable | Overrides |
|---|---|
| `APP_ENV` | `development` (default) or `production` |
| `HOST`, `PORT` | `[server]` |
| `LOGGING_APP_LOG` | `[logging] app_log` |
| `CORS_ALLOWED_ORIGINS` | `[cors] allowed_origins` (comma separated) |
| `DATABASE_DRIVER`, `DATABASE_URL` | `[database]` |
| `JWT_SECRET`, `CSRF_SECRET`, `API_KEY` | secrets (only from the environment or `.env`) |
| `JOBS_<KEY>` | `[jobs]` keys |
| `JOBS_SCHEDULE_<NAME>` | the expression of one scheduled task |

## App commands

Your app is one binary. During development run it with
`cargo run -- <command>`; in production run the built binary
(`./target/release/my-app <command>`).

| Command | Meaning |
|---|---|
| (nothing) or `serve` | start the HTTP server |
| `migrate` | run new migrations |
| `migrate --seed` | migrate, then seed |
| `migrate:status` | `Ran` / `Pending` per migration |
| `migrate:rollback [--step=N]` | undo the last batch or N migrations |
| `migrate:reset` | undo every migration |
| `migrate:refresh [--seed]` | reset and migrate again |
| `migrate:fresh [--seed]` | drop every table and migrate |
| `db:seed [--class=Name]` | run all seeders or one |
| `queue:work [--once] [--queues a,b] [--concurrency N]` | background worker |
| `queue:status`, `queue:monitor`, `queue:failed [--limit N]` | inspect the queue |
| `queue:retry <id\|all> [--reset-attempts]`, `queue:forget <id>` | failed jobs |
| `queue:flush`, `queue:clear [queue]` | clean up |
| `queue:pause <queue>`, `queue:resume <queue>` | |
| `schedule:run`, `schedule:list` | scheduled tasks |

In production (`APP_ENV=production`), `migrate:rollback`,
`migrate:reset`, `migrate:refresh` and `migrate:fresh` are refused unless
you add `--force`:

```text
refusing `migrate:fresh` in production: it deletes data (add --force)
```

## The generator: `fornthulani`

### `fornthulani new`

```text
fornthulani new <name> [--db sqlite|postgres|mysql] [--orm]
                       [--fornthulani-path <dir>] [--fornthulani-version <x.y>]
```

| Option | Meaning |
|---|---|
| (none) | a minimal API: routes, controllers, logging, CORS, security headers; no database |
| `--db sqlite\|postgres\|mysql` | adds the ORM, migrations, seeders, validation, JWT auth (`/register`, `/login`, `/me`), policies, observers and jobs |
| `--orm` | the same as `--db sqlite` |
| `--fornthulani-path <dir>` | depend on a local checkout (default `../fornthulani`) |
| `--fornthulani-version <x.y>` | depend on crates.io instead |

The name may contain `a-z`, `0-9`, `-` and `_`.

### `fornthulani g` (also `make`, `generate`)

Run inside a project folder. Every command prints the files it created
or changed. Existing files are never overwritten.

| Command | Creates | Database app only |
|---|---|---|
| `g route <name>` | `GET /<name>` route and controller (folders: `admin/stats`) | |
| `g controller <name>` | a controller file (folders: `admin/reports`) | |
| `g service <name>` | `src/services/<name>.rs`, business logic without HTTP (folders: `billing/invoice`) | |
| `g plugin <name>` | a middleware in `src/plugins` | |
| `g model <Name> [fields]` | model and migration | yes |
| `g migration <name>` | an empty, timestamped migration | yes |
| `g request <Name> [fields]` | `Store<Name>` / `Update<Name>` validation (folders: `admin/Order`) | yes |
| `g resource <Name> [fields] [--owned]` | model, migration, requests, CRUD controller, protected routes, policy (folders: `admin/Order`) | yes |
| `g job <Name>` | a job in `src/jobs`, registered with the worker | yes |
| `g policy <Name>` | a policy, registered in `src/policies/mod.rs` | yes |
| `g observer <Name>` | an observer, registered in `src/observers/mod.rs` | yes |
| `g package <name> [--path dir] [--fornthulani-version x.y]` | a standalone plugin crate you can publish | |

Fields are `name:type` with an optional `?` for nullable, for example
`title:string body:text? author_id:foreign`. All types are listed in
[chapter 24](24-model-types.md). `id`, `created_at`, `updated_at` and
`deleted_at` are added automatically and refused as field names.

`--owned` adds a `user_id` column that is set from the token on create
and a policy that lets only the owner update or delete.

`g policy Post` fails if `g resource Post` already created that policy.

### Generating into folders

`route`, `controller`, `service`, `request` and `resource` accept a path
with up to 3 folders. Names without `/` work exactly as before.

```sh
fornthulani g resource Order total:decimal --owned   # /orders (model, table, policy)
fornthulani g resource admin/Order total:decimal     # /admin/orders
fornthulani g resource user/Order total:decimal      # /user/orders
fornthulani g resource admin/shop/Product name:string # /admin/shop/products
fornthulani g route admin/stats                      # GET /admin/stats
fornthulani g controller admin/reports               # src/controllers/admin/reports.rs
fornthulani g service billing/invoice                # src/services/billing/invoice.rs
fornthulani g request api/v1/Order total:decimal     # src/requests/api/v1/order.rs
```

What `g resource admin/Order ...` writes:

| File | Rust path / URL |
|---|---|
| `src/requests/admin/order.rs` | `crate::requests::admin::order::{StoreOrder, UpdateOrder}` |
| `src/controllers/admin/order.rs` | `crate::controllers::admin::order` |
| `src/routes/admin/order.rs` | `/admin/orders`, names `admin.orders.index` ... |
| `src/routes/admin/mod.rs` | `router.group("/admin", ..)` with every route of the folder |

- The model, table and policy are shared: `src/models/order.rs`, table
  `orders`, `src/policies/order_policy.rs`. The first `resource` creates
  them; later ones in other folders reuse them (give the same fields, they
  are used for validation).
- If the model is owned (`user_id`), every folder's controller is owned too,
  so the owner is always set from the token.
- Each folder gets one route group, registered once in `src/routes/mod.rs`.
  Nested folders nest groups (`/admin` then `/shop`). The generator adds
  new routes before the `// fornthulani:group-register` line; keep it.
- `model`, `migration`, `job`, `policy`, `observer`, `plugin` and `package`
  refuse folders (they are shared by the whole app).
- Safe by default: each part must be a valid Rust name (`..`, empty parts
  and absolute paths are refused), nothing is overwritten, and a file
  `admin.rs` next to a new folder `admin/` is refused before anything is
  written.

## Project files at a glance

| Path | Contains |
|---|---|
| `fornthulani.toml`, `.env`, `.env.example` | configuration |
| `src/main.rs` | startup and the commands above |
| `src/config.rs` | the typed configuration |
| `src/app.rs`, `src/routes/` | the router |
| `src/controllers/` | HTTP handlers |
| `src/requests/` | validation (FormRequests) |
| `src/models/`, `src/migrations/`, `src/seeders/` | database |
| `src/policies/`, `src/observers/`, `src/jobs/` | authorization, events, background work |
| `src/services/` | business logic |
| `src/plugins/` | auth, CORS, logging and your middleware |
| `storage/logs/` | log files |

More detail: [project structure](03-project-structure.md).

Next: [Glossary](33-glossary.md)
