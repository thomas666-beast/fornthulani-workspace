# 4. Configuration and secrets

Settings come from four places. The first one that has a value wins:

1. **real environment variables** (`PORT=9000 cargo run`, Docker, Kubernetes)
2. **`.env`** in the project folder (secrets for your machine, gitignored)
3. **`fornthulani.toml`** (normal settings, committed to git)
4. built-in defaults

The rule of thumb: **settings in `fornthulani.toml`, secrets in `.env` or
the environment.** `fornthulani.toml` never contains a password or key, so it
is safe to commit and review.

## 4.1 `fornthulani.toml`

```toml
[server]
host = "127.0.0.1"         # 0.0.0.0 in a container
port = 8080
production = false         # or APP_ENV=production
max_body_bytes = 1048576   # 1 MiB; bigger bodies get 413

[logging]
app_log = "storage/logs/app.log"
to_stdout = true

[[logging.channels]]       # extra log files, see chapter 15
name = "auth"
path = "storage/logs/auth.log"
mirror_to_app = true

[cors]
allowed_origins = []       # e.g. ["https://app.example.com"], see chapter 16

[database]
driver = "sqlite"          # "sqlite", "postgres" or "mysql"
url = "app.db"             # SQLite only; for servers use DATABASE_URL in .env
max_connections = 10
statement_timeout_ms = 5000  # a slow query is cancelled after 5 s

[auth]
issuer = "app"
audience = "app-api"
token_ttl_secs = 900       # tokens expire after 15 minutes
rate_per_minute = 300      # per client IP, all routes
login_rate_per_minute = 5  # per client IP, POST /login

[jobs]
default_queue = "default"
poll_interval_ms = 500
max_concurrency = 4
default_max_attempts = 3
default_timeout_secs = 60
schedule_enabled = true
```

## 4.2 `.env`

Created by `fornthulani new` with fresh random secrets, permission `0600`
(only you can read it), and listed in `.gitignore`:

```sh
APP_ENV=development
DATABASE_URL=postgres://shop:change-me@127.0.0.1:5432/shop
JWT_SECRET=6Nq...43 random characters...
CSRF_SECRET=...
API_KEY=...
```

`.env.example` has the same keys without values. Commit that one so a new
team member knows what to fill in.

Make a new secret any time with:

```sh
$ openssl rand -base64 32
```

## 4.3 Environment variables

| Variable | Overrides |
|---|---|
| `APP_ENV` | `production` / `prod` turns on production mode |
| `HOST`, `PORT` | `[server] host`, `port` |
| `DATABASE_DRIVER`, `DATABASE_URL` | `[database] driver`, `url` |
| `JWT_SECRET`, `CSRF_SECRET`, `API_KEY` | secrets (`[auth]`) |
| `CORS_ALLOWED_ORIGINS` | comma separated list |
| `LOGGING_APP_LOG` | `[logging] app_log` |
| `JOBS_<KEY>` | any `[jobs]` key, e.g. `JOBS_MAX_CONCURRENCY=8` (real environment only, not `.env`) |

## 4.4 Production mode

`APP_ENV=production` (or `production = true`) changes the following:

- the server uses its production preset (JSON errors; generated apps
  already turn this on in development too),
- `migrate:fresh`, `migrate:reset`, `migrate:refresh` and `migrate:rollback`
  are refused unless you add `--force`,
- the demo user seeder refuses to run,
- startup fails if `DATABASE_URL` still contains the example password.

In every mode, startup fails if `JWT_SECRET` is shorter than 32 bytes. A
weak key would let anyone forge tokens, so the app will not start with one.

## 4.5 Reading config in your code

```rust
let cfg = crate::config::get();          // &'static Config, loaded once
let ttl = cfg.auth.token_ttl_secs;
if cfg.server.production { /* ... */ }
```

Add your own section in three steps:

```rust
// src/config.rs
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct MailConfig {
    pub from: String,
    pub smtp_host: String,
    #[serde(skip)]            // a secret: never read from the toml file
    pub smtp_password: String,
}

impl Default for MailConfig {
    fn default() -> Self {
        Self { from: "noreply@example.com".into(), smtp_host: "localhost".into(), smtp_password: String::new() }
    }
}

// 1. add the field to `Config`:     pub mail: MailConfig,
// 2. read the secret in `apply_env`: if let Some(v) = env("SMTP_PASSWORD") { self.mail.smtp_password = v; }
// 3. use it:                        crate::config::get().mail.from
```

```toml
# fornthulani.toml
[mail]
from = "hello@shop.example"
smtp_host = "smtp.example.com"
```

Do not derive `Debug` on a struct that holds a secret without redacting it.
The generated `AuthConfig` shows how: its `Debug` prints `"<redacted>"`.

Next: [Routing](05-routing.md).
