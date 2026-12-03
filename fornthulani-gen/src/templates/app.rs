use std::path::PathBuf;

use super::{ThulaniDep, render};

/// Which database a generated app uses (`--db`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbKind {
    Sqlite,
    Postgres,
    Mysql,
}

impl DbKind {
    pub fn driver(self) -> &'static str {
        match self {
            DbKind::Sqlite => "sqlite",
            DbKind::Postgres => "postgres",
            DbKind::Mysql => "mysql",
        }
    }

    fn example_url(self) -> &'static str {
        match self {
            DbKind::Sqlite => "app.db",
            DbKind::Postgres => "postgres://app:secret@127.0.0.1:5432/app",
            DbKind::Mysql => "mysql://app:secret@127.0.0.1:3306/app",
        }
    }
}

/// Secrets generated for a new app. They go to `.env` (gitignored), never
/// to `fornthulani.toml`.
pub struct Secrets<'a> {
    pub jwt: &'a str,
    pub csrf: &'a str,
    pub api_key: &'a str,
}

pub fn files(
    name: &str,
    dep: &ThulaniDep,
    db: Option<DbKind>,
    secrets: &Secrets<'_>,
) -> Vec<(PathBuf, String)> {
    let orm = db.is_some();
    let mut v = vec![
        (PathBuf::from("Cargo.toml"), cargo_toml(name, dep, db)),
        (PathBuf::from(".gitignore"), gitignore(orm)),
        (PathBuf::from("fornthulani.toml"), fornthulani_toml(db)),
        (PathBuf::from(".env"), dot_env(db, Some(secrets))),
        (PathBuf::from(".env.example"), dot_env(db, None)),
        (PathBuf::from("README.md"), readme(name, db)),
        (PathBuf::from("curl.sh"), curl_sh(orm)),
        (
            PathBuf::from("src/main.rs"),
            if orm { MAIN_ORM } else { MAIN }.to_string(),
        ),
        (
            PathBuf::from("src/app.rs"),
            if orm { APP_ORM } else { APP_PLAIN }.to_string(),
        ),
        (
            PathBuf::from("src/config.rs"),
            if orm {
                format!("{CONFIG_ORM}{DOTENV}")
            } else {
                format!("{CONFIG_PLAIN}{DOTENV}")
            },
        ),
        (
            PathBuf::from("src/routes/mod.rs"),
            if orm {
                ROUTES_MOD_ORM
            } else {
                ROUTES_MOD_PLAIN
            }
            .to_string(),
        ),
        (
            PathBuf::from("src/routes/hello.rs"),
            ROUTES_HELLO.to_string(),
        ),
        (
            PathBuf::from("src/controllers/mod.rs"),
            if orm {
                "pub mod auth;\npub mod hello;\n"
            } else {
                "pub mod hello;\n"
            }
            .to_string(),
        ),
        (
            PathBuf::from("src/controllers/hello.rs"),
            CONTROLLERS_HELLO.to_string(),
        ),
        (
            PathBuf::from("src/services/mod.rs"),
            "pub mod hello_service;\n".to_string(),
        ),
        (
            PathBuf::from("src/services/hello_service.rs"),
            SERVICES_HELLO.to_string(),
        ),
        (
            PathBuf::from("src/plugins/mod.rs"),
            if orm {
                PLUGINS_MOD_ORM
            } else {
                PLUGINS_MOD_PLAIN
            }
            .to_string(),
        ),
        (
            PathBuf::from("src/plugins/logging.rs"),
            PLUGINS_LOGGING.to_string(),
        ),
        (
            PathBuf::from("src/plugins/cors.rs"),
            PLUGINS_CORS.to_string(),
        ),
    ];

    if orm {
        v.push((
            PathBuf::from("src/plugins/auth.rs"),
            PLUGINS_AUTH.to_string(),
        ));
        v.push((
            PathBuf::from("src/controllers/auth.rs"),
            CONTROLLERS_AUTH.to_string(),
        ));
        v.push((PathBuf::from("src/routes/auth.rs"), ROUTES_AUTH.to_string()));
        v.push((
            PathBuf::from("src/requests/mod.rs"),
            "pub mod login;\n".to_string(),
        ));
        v.push((
            PathBuf::from("src/requests/login.rs"),
            REQUESTS_LOGIN.to_string(),
        ));
        v.push((
            PathBuf::from("src/models/mod.rs"),
            "pub mod user;\n".to_string(),
        ));
        v.push((PathBuf::from("src/models/user.rs"), MODELS_USER.to_string()));
        v.push((
            PathBuf::from("src/db.rs"),
            db_rs(db.unwrap_or(DbKind::Sqlite)),
        ));
        v.push((PathBuf::from("src/seeders.rs"), SEEDERS.to_string()));
        v.push((
            PathBuf::from("src/migrations/mod.rs"),
            MIGRATIONS_MOD.to_string(),
        ));
        v.push((
            PathBuf::from("src/migrations/m20260101000001_create_users_table.rs"),
            MIGRATION_CREATE_USERS.to_string(),
        ));
        use super::extras;
        v.push((
            PathBuf::from("src/jobs/mod.rs"),
            extras::JOBS_MOD.to_string(),
        ));
        v.push((
            PathBuf::from("src/jobs/send_welcome_email.rs"),
            extras::JOB_SEND_WELCOME.to_string(),
        ));
        v.push((
            PathBuf::from("src/policies/mod.rs"),
            extras::POLICIES_MOD.to_string(),
        ));
        v.push((
            PathBuf::from("src/observers/mod.rs"),
            extras::OBSERVERS_MOD.to_string(),
        ));
        v.push((
            PathBuf::from("src/observers/user_observer.rs"),
            extras::USER_OBSERVER.to_string(),
        ));
    }
    v
}

/// crates.io versions of the workspace crates (used with `--fornthulani-version`).
const V_LOG: &str = "0.1";
const V_CORS: &str = "0.2";
const V_JSON_BODY: &str = "0.2";
const V_ORM: &str = "0.4";
const V_VALIDATE: &str = "0.1";
const V_AUTH: &str = "0.1";
const V_JOBS: &str = "0.1";
const V_POLICY: &str = "0.1";

fn cargo_toml(name: &str, dep: &ThulaniDep, db: Option<DbKind>) -> String {
    let mut extra = String::new();
    extra.push_str(&dep.plugin_line("fornthulani-plugin-log", V_LOG, &[]));
    extra.push('\n');
    extra.push_str(&dep.plugin_line("fornthulani-plugin-cors", V_CORS, &[]));
    extra.push('\n');
    extra.push_str(&dep.plugin_line("fornthulani-plugin-json-body", V_JSON_BODY, &[]));
    extra.push('\n');
    if let Some(db) = db {
        // only the driver you use is compiled
        extra.push_str(&dep.plugin_line_no_default(
            "fornthulani-plugin-orm",
            V_ORM,
            &[db.driver(), "validation"],
        ));
        extra.push('\n');
        extra.push_str(&dep.plugin_line_no_default(
            "fornthulani-plugin-jobs",
            V_JOBS,
            &[db.driver()],
        ));
        extra.push('\n');
        extra.push_str(&dep.plugin_line("fornthulani-plugin-policy", V_POLICY, &[]));
        extra.push('\n');
        extra.push_str(&dep.plugin_line("fornthulani-plugin-validate", V_VALIDATE, &[]));
        extra.push('\n');
        extra.push_str(&dep.plugin_line("fornthulani-plugin-auth", V_AUTH, &[]));
        extra.push('\n');
    }
    render(
        r#"[package]
name = "__NAME__"
version = "0.1.0"
edition = "2024"
rust-version = "1.89"

[dependencies]
__DEP__
__EXTRA__serde = { version = "1", features = ["derive"] }
serde_json = "1"
toml = "0.8"

[profile.release]
overflow-checks = true
panic = "unwind"
"#,
        &[
            ("NAME", name),
            ("DEP", dep.to_cargo_line().as_str()),
            ("EXTRA", extra.as_str()),
        ],
    )
}

fn gitignore(orm: bool) -> String {
    // `.env` holds the secrets; `fornthulani.toml` holds none and is committed.
    let mut s = String::from("/target\n/storage/logs/*.log\n.env\n");
    if orm {
        s.push_str("*.db\n*.db-wal\n*.db-shm\n");
    }
    s
}

fn fornthulani_toml(db: Option<DbKind>) -> String {
    let mut s = String::from(
        r#"# Application settings. No secrets here: they live in `.env`
# (gitignored) or in real environment variables, which always win.

[server]
host = "127.0.0.1"
port = 8080
production = false        # or APP_ENV=production
max_body_bytes = 1048576

[logging]
app_log = "storage/logs/app.log"
to_stdout = true

[[logging.channels]]
name = "auth"
path = "storage/logs/auth.log"
mirror_to_app = true

[[logging.channels]]
name = "db"
path = "storage/logs/db.log"
mirror_to_app = true

[cors]
# Browser origins allowed to call this API, e.g. ["https://app.example.com"].
# Empty = CORS off (server-to-server / mobile only). "*" = any origin,
# which never sends credentials. Override with CORS_ALLOWED_ORIGINS=a,b
allowed_origins = []
"#,
    );
    if let Some(db) = db {
        let url = if db == DbKind::Sqlite {
            "url = \"app.db\"\n".to_string()
        } else {
            "# url: set DATABASE_URL in `.env` (it contains a password)\n".to_string()
        };
        s.push_str(&format!(
            r#"
[database]
# "sqlite", "postgres" or "mysql" (MySQL 8+ / MariaDB 10.5+)
driver = "{driver}"
{url}max_connections = 10
statement_timeout_ms = 5000

[auth]
issuer = "app"
audience = "app-api"
token_ttl_secs = 900
rate_per_minute = 300
login_rate_per_minute = 5

[jobs]
# Background jobs live in the same database (tables `jobs`, `job_batches`).
# Every key can be overridden with JOBS_<KEY>, e.g. JOBS_MAX_CONCURRENCY=8
default_queue = "default"
poll_interval_ms = 500        # sleep when no job is ready
max_concurrency = 4           # worker threads for `queue:work`
default_max_attempts = 3
default_timeout_secs = 60
schedule_enabled = true
"#,
            driver = db.driver(),
        ));
    }
    s
}

/// `.env` (with fresh secrets) or `.env.example` (placeholders, committed).
fn dot_env(db: Option<DbKind>, secrets: Option<&Secrets<'_>>) -> String {
    let mut s = String::from(if secrets.is_some() {
        "# Local secrets. Never commit this file (it is in .gitignore).\n\
         # Real environment variables override anything here.\n"
    } else {
        "# Copy to `.env` and fill in. Generate secrets with: openssl rand -base64 32\n"
    });
    s.push_str("APP_ENV=development\n");
    if let Some(db) = db {
        if db != DbKind::Sqlite {
            s.push_str(&format!("DATABASE_URL={}\n", db.example_url()));
        }
        match secrets {
            Some(k) => s.push_str(&format!(
                "JWT_SECRET={}\nCSRF_SECRET={}\nAPI_KEY={}\n",
                k.jwt, k.csrf, k.api_key
            )),
            None => s.push_str("JWT_SECRET=\nCSRF_SECRET=\nAPI_KEY=\n"),
        }
    }
    s
}

fn readme(name: &str, db: Option<DbKind>) -> String {
    let auth_section = match db {
        Some(db) => format!(
            r#"
## Auth

A demo user is created by `cargo run -- migrate --seed` (development only;
the seeder refuses to run when `APP_ENV=production`):

- email: `demo@example.com`
- password: `hunter2hunter2`

    curl -X POST http://127.0.0.1:8080/login \
         -H 'content-type: application/json' \
         -d '{{"email":"demo@example.com","password":"hunter2hunter2"}}'

    curl http://127.0.0.1:8080/me -H "Authorization: Bearer <token>"

Generated resources (`fornthulani g resource Post title:string`) keep
reads public and require the token for `POST`, `PUT`, `PATCH` and
`DELETE`. Edit `src/routes/<name>.rs` to change that.

## Policies (who may do what)

Each resource gets a policy in `src/policies/<name>_policy.rs`; the
controller calls it before writing. Anything not allowed is denied (403).

    fornthulani g resource Post title:string --owned   # only the author may edit/delete
    fornthulani g policy Comment                       # for an existing model

    policies::authorize(req, Ability::Update, &post)?;  // in a controller

## Observers (on create, on update, ...)

    fornthulani g observer Post    # src/observers/post_observer.rs

Hooks: `creating`, `created`, `updating`, `updated`, `saving`, `saved`,
`deleting`, `deleted`, `restoring`, `restored`. The example
`UserObserver::created` queues a welcome-email job.

## Background jobs and the scheduler

    fornthulani g job SendInvoice                  # src/jobs/send_invoice.rs
    SendInvoice {{}}.dispatch()?;                  // from a controller

    cargo run -- queue:work       # the worker (second process), all queues
    cargo run -- queue:status     # pending / failed per queue
    cargo run -- queue:failed     # then queue:retry <id>|all
    cargo run -- schedule:run     # run due tasks from src/jobs/mod.rs (cron: every minute)

## CORS

Off by default (best for microservices). For a browser frontend:

    [cors]
    allowed_origins = ["https://app.example.com"]

## Database

This app uses **{driver}**. To switch, change `driver` in `fornthulani.toml`,
the matching feature of `fornthulani-plugin-orm` and `fornthulani-plugin-jobs`
in `Cargo.toml` (`sqlite`, `postgres` or `mysql`), and `DATABASE_URL` in `.env`.

    cargo run -- migrate            # run pending migrations
    cargo run -- migrate --seed     # ... and the seeders
    cargo run -- migrate:status
    cargo run -- migrate:rollback
    cargo run -- db:seed

## Secrets

`fornthulani` generated `JWT_SECRET`, `CSRF_SECRET` and `API_KEY` into
`.env`, which is gitignored. In production set them as real environment
variables (or a secret manager) and keep `.env` off the server.
"#,
            driver = db.driver()
        ),
        None => String::new(),
    };

    render(
        r#"# __NAME__

A [fornthulani](https://github.com/thomas666-beast/fornthulani) API.

## Run

    cargo run -- migrate --seed    # (apps with a database)
    cargo run

Then in another terminal:

    ./curl.sh

## Logging

Logs go to `storage/logs/app.log`. Add channels in `fornthulani.toml`:

    [[logging.channels]]
    name = "db"
    path = "storage/logs/db.log"
    mirror_to_app = true
__AUTH__"#,
        &[("NAME", name), ("AUTH", &auth_section)],
    )
}

fn curl_sh(orm: bool) -> String {
    let me_body_check = if orm {
        r#"
echo "== Timestamps =="
ME=$(curl -s "$BASE/me" -H "Authorization: Bearer $TOKEN")
CREATED=$(echo "$ME" | jget "['created_at']")
[[ -n "$CREATED" ]] && ok "created_at populated" || no "created_at empty"
"#
    } else {
        ""
    };

    let auth_checks = if orm {
        r#"
echo "== Login =="
S=$(status -X POST "$BASE/login" -H 'content-type: application/json' -d '{"email":"wrong@x.io","password":"xxxxxxxx"}')
[[ "$S" == "401" ]] && ok "POST /login (bad creds)" || no "POST /login bad ($S)"

LOGIN=$(curl -s -X POST "$BASE/login" -H 'content-type: application/json' \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PASSWORD\"}")
TOKEN=$(echo "$LOGIN" | jget "['token']")
[[ -n "$TOKEN" ]] && ok "POST /login (good creds)" || no "POST /login good"

echo "== Me =="
S=$(status "$BASE/me"); [[ "$S" == "401" ]] && ok "GET /me (no token)" || no "GET /me no token ($S)"
S=$(status "$BASE/me" -H "Authorization: Bearer $TOKEN")
[[ "$S" == "200" ]] && ok "GET /me (with token)" || no "GET /me with token ($S)"
"#
    } else {
        ""
    };

    let logging_checks = if orm {
        r#"
echo "== Logging =="
[[ -f storage/logs/app.log ]] && ok "app.log exists" || no "app.log missing"
[[ -f storage/logs/auth.log ]] && ok "auth.log exists" || no "auth.log missing"
"#
    } else {
        r#"
echo "== Logging =="
[[ -f storage/logs/app.log ]] && ok "app.log exists" || no "app.log missing"
"#
    };

    render(
        r#"#!/usr/bin/env bash
set -euo pipefail
BASE="${BASE:-http://127.0.0.1:8080}"
EMAIL="${EMAIL:-demo@example.com}"
PASSWORD="${PASSWORD:-hunter2hunter2}"

PASS=0
FAIL=0
ok() { echo "  ok $1"; PASS=$((PASS+1)); }
no() { echo "  FAIL $1"; FAIL=$((FAIL+1)); }
status() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
jget() { python3 -c "import sys,json;print(json.load(sys.stdin)$1)" 2>/dev/null || echo ""; }

echo "== Hello =="
S=$(status "$BASE/hello"); [[ "$S" == "200" ]] && ok "GET /hello" || no "GET /hello ($S)"
S=$(status -X POST "$BASE/echo" -H 'content-type: application/json' -d '{"message":"hi"}')
[[ "$S" == "200" ]] && ok "POST /echo" || no "POST /echo ($S)"
S=$(status -X POST "$BASE/echo" -H 'content-type: text/plain' -d 'hi')
[[ "$S" == "415" ]] && ok "POST /echo (not json) -> 415" || no "POST /echo not json ($S)"
__AUTH_CHECKS____TIMESTAMPS____LOGGING__
echo
echo "Passed: $PASS  Failed: $FAIL"
[[ $FAIL -eq 0 ]] || exit 1
"#,
        &[
            ("AUTH_CHECKS", auth_checks),
            ("TIMESTAMPS", me_body_check),
            ("LOGGING", logging_checks),
        ],
    )
}

const MAIN: &str = r#"mod app;
mod config;
mod controllers;
mod plugins;
mod routes;
mod services;

use fornthulani::{Server, ServerConfig};

fn main() -> std::io::Result<()> {
    let cfg = config::get();
    let server_cfg = if cfg.server.production {
        ServerConfig::production()
    } else {
        ServerConfig::development()
    }
    .max_body_bytes(cfg.server.max_body_bytes)
    .api_only(true); // JSON errors and API security headers, also in development

    let server = Server::with_config(app::build_router(), server_cfg)
        .with_app_config(cfg.clone());
    let server = plugins::register(server);

    let addr = format!("{}:{}", cfg.server.host, cfg.server.port);
    let mode = if cfg.server.production { "production" } else { "development" };
    println!("listening on http://{addr} ({mode})");
    server.run_blocking(&addr)
}
"#;

const MAIN_ORM: &str = r#"mod app;
mod config;
mod controllers;
mod db;
mod jobs;
mod migrations;
mod models;
mod observers;
mod plugins;
mod policies;
mod requests;
mod routes;
mod seeders;
mod services;

use fornthulani::{Server, ServerConfig};

fn fail(e: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

fn main() -> std::io::Result<()> {
    let cfg = config::get();
    db::connect(cfg).map_err(fail)?;
    observers::register();
    policies::register();
    jobs::boot(cfg);

    // `cargo run -- migrate [--seed]`, `migrate:rollback [--step=N]`,
    // `migrate:status`, `migrate:fresh`, `db:seed [--class=Name]`,
    // `queue:work`, `queue:status`, `queue:failed`, `schedule:run`, ...
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("serve") => {}
        Some(c) if c.starts_with("migrate") || c.starts_with("db:") => {
            let destructive = matches!(
                c,
                "migrate:fresh" | "migrate:reset" | "migrate:refresh" | "migrate:rollback"
            );
            if destructive && cfg.server.production && !args.iter().any(|a| a == "--force") {
                eprintln!("refusing `{c}` in production: it deletes data (add --force)");
                std::process::exit(1);
            }
            let conn = fornthulani_plugin_orm::Db::get().map_err(fail)?;
            let out = migrations::migrator().command(&*conn, &args).map_err(fail)?;
            for line in out.lines {
                println!("{line}");
            }
            return Ok(());
        }
        Some(c) if c.starts_with("queue:") || c.starts_with("schedule:") => {
            plugins::logging::init_from_config(cfg);
            let schedule = jobs::schedule();
            if let Some(result) = fornthulani_plugin_jobs::cli::handle(&args, Some(&schedule)) {
                result.map_err(fail)?;
                return Ok(());
            }
            eprintln!("unknown command `{c}` (try: queue:work, queue:status, queue:failed, queue:retry, schedule:run, schedule:list)");
            std::process::exit(2);
        }
        Some(other) => {
            eprintln!("unknown command `{other}` (try: serve, migrate, migrate:status, db:seed, queue:work, schedule:run)");
            std::process::exit(2);
        }
    }

    let server_cfg = if cfg.server.production {
        ServerConfig::production()
    } else {
        ServerConfig::development()
    }
    .max_body_bytes(cfg.server.max_body_bytes)
    .api_only(true); // JSON errors and API security headers, also in development

    let jwt = plugins::auth::jwt();

    let server = Server::with_config(app::build_router(jwt.clone()), server_cfg)
        .with_app_config(cfg.clone());
    let server = plugins::register(server, jwt);

    let addr = format!("{}:{}", cfg.server.host, cfg.server.port);
    let mode = if cfg.server.production { "production" } else { "development" };
    println!("listening on http://{addr} ({mode})");
    server.run_blocking(&addr)
}
"#;

const APP_PLAIN: &str = r#"use fornthulani::Router;

use crate::routes;

pub fn build_router() -> Router {
    let mut router = Router::new();
    routes::register(&mut router);
    router
}
"#;

const APP_ORM: &str = r#"use fornthulani::Router;
use fornthulani_plugin_auth::prelude::Jwt;

use crate::routes;

pub fn build_router(jwt: Jwt) -> Router {
    let mut router = Router::new();
    routes::register(&mut router, jwt);
    router
}
"#;

const ROUTES_MOD_PLAIN: &str = r#"pub mod hello;

use fornthulani::Router;

pub fn register(router: &mut Router) {
    hello::register(router);
}
"#;

const ROUTES_MOD_ORM: &str = r#"pub mod auth;
pub mod hello;

use fornthulani::Router;
use fornthulani_plugin_auth::prelude::Jwt;

pub fn register(router: &mut Router, jwt: Jwt) {
    hello::register(router);
    auth::register(router, jwt);
}
"#;

const ROUTES_HELLO: &str = r#"use fornthulani::Router;

use crate::controllers::hello;

pub fn register(router: &mut Router) {
    router.get("/hello", hello::hello).name("hello");
    router.post("/echo", hello::echo).name("echo");
}
"#;

const ROUTES_AUTH: &str = r#"use fornthulani::Router;
use fornthulani_plugin_auth::prelude::*;

use crate::controllers::auth;

pub fn register(router: &mut Router, jwt: Jwt) {
    router
        .post("/login", auth::login)
        .with(RateLimit::per_minute(crate::config::get().auth.login_rate_per_minute))
        .name("login");
    router
        .get("/me", auth::me)
        .with(JwtAuth::<NoClaims>::new(jwt))
        .name("me");
}
"#;

const CONTROLLERS_HELLO: &str = r#"use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_json_body::JsonBody;
use serde::{Deserialize, Serialize};

use crate::services::hello_service;

pub fn hello(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let greeting = hello_service::greet("fornthulani");
    Ok(Response::json(Status::OK, &greeting))
}

/// Unknown fields are rejected, so typos never pass silently.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Echo {
    pub message: String,
}

/// `POST /echo {"message":"hi"}`: 415 if not JSON, 400 if malformed.
pub fn echo(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: Echo = req.json()?;
    Ok(Response::json(Status::OK, &input))
}
"#;

const CONTROLLERS_AUTH: &str = r#"use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_auth::prelude::*;
use fornthulani_plugin_orm::Model;
use fornthulani_plugin_validate::ValidateExt;
use serde_json::json;

use crate::models::user::User;
use crate::requests::login::LoginInput;

pub fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: LoginInput = req.validated()?;

    let hasher = req.provided::<PasswordHasher>()?;
    let user = User::query().where_eq("email", input.email.clone()).first()?;

    let ok = match &user {
        Some(u) => hasher.verify(&input.password, &u.password_hash),
        None => hasher.verify_dummy(&input.password),
    };

    let user = user
        .filter(|_| ok)
        .ok_or_else(|| ThulaniError::Unauthorized("invalid credentials".into()))?;

    let id = user.id.unwrap_or(0);
    let token = req.jwt()?.issue(&id.to_string(), NoClaims {})?;

    Ok(Response::json(
        Status::OK,
        &json!({
            "token": token,
            "token_type": "Bearer",
            "expires_in": crate::config::get().auth.token_ttl_secs,
        }),
    ))
}

pub fn me(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let user = crate::plugins::auth::user(req)?;
    Ok(Response::json(Status::OK, &user.public_json()))
}
"#;

const REQUESTS_LOGIN: &str = r#"use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

impl FormRequest for LoginInput {
    fn rules() -> Rules {
        Rules::new()
            .field("email", "required|email|max:255")
            .field("password", "required|string|min:8")
    }
}
"#;

const MODELS_USER: &str = r#"use fornthulani_plugin_orm::Model;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Option<i64>,
    pub email: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl Model for User {
    const TABLE: &'static str = "users";
    const FILLABLE: &'static [&'static str] = &["email", "password_hash"];
    const HIDDEN: &'static [&'static str] = &["password_hash"];

    fn id(&self) -> Option<i64> {
        self.id
    }
}
"#;

const SERVICES_HELLO: &str = r#"use serde::Serialize;

#[derive(Serialize)]
pub struct Greeting {
    pub message: String,
    pub from: String,
}

pub fn greet(name: &str) -> Greeting {
    Greeting {
        message: format!("hello, {name}"),
        from: "fornthulani".into(),
    }
}
"#;

const PLUGINS_MOD_PLAIN: &str = r#"pub mod cors;
pub mod logging;

use fornthulani::Server;

pub fn register(server: Server) -> Server {
    logging::init_from_server(&server);
    let server = server.with_middleware(logging::middleware());
    cors::apply(server, crate::config::get())
}
"#;

const PLUGINS_MOD_ORM: &str = r#"pub mod auth;
pub mod cors;
pub mod logging;

use fornthulani::Server;
use fornthulani_plugin_auth::prelude::Jwt;

pub fn register(server: Server, jwt: Jwt) -> Server {
    logging::init_from_server(&server);
    let server = server.with_middleware(logging::middleware());
    let server = cors::apply(server, crate::config::get());
    auth::init_from_server(server, jwt)
}
"#;

const PLUGINS_CORS: &str = r#"//! CORS from `[cors] allowed_origins` (off when the list is empty).

use fornthulani::Server;
use fornthulani_plugin_cors::Cors;

use crate::config::Config;

pub fn apply(server: Server, cfg: &Config) -> Server {
    let origins = &cfg.cors.allowed_origins;
    if origins.is_empty() {
        server
    } else if origins.iter().any(|o| o == "*") {
        server.with_middleware(Cors::permissive())
    } else {
        server.with_middleware(Cors::restricted(origins.iter().cloned()))
    }
}
"#;

const PLUGINS_LOGGING: &str = r#"use fornthulani::Server;

pub fn init_from_server(server: &Server) {
    match server.app_config::<crate::config::Config>() {
        Some(c) => init_from_config(c),
        None => eprintln!("[logging] no app config on server"),
    }
}

/// Logging without a server (e.g. the queue worker).
pub fn init_from_config(cfg: &crate::config::Config) {
    if let Err(e) =
        fornthulani_plugin_log::init_both(cfg.logging.app_log.as_str(), cfg.logging.to_stdout)
    {
        eprintln!("[logging] cannot open `{}`: {e}", cfg.logging.app_log);
        return;
    }

    for ch in &cfg.logging.channels {
        match fornthulani_plugin_log::add_channel(ch.name.clone(), ch.path.as_str()) {
            Ok(b) => {
                b.mirror_to_app(ch.mirror_to_app);
            }
            Err(e) => {
                eprintln!("[logging] cannot open channel `{}`: {e}", ch.name);
            }
        }
    }
}

pub fn middleware() -> fornthulani_plugin_log::Log {
    fornthulani_plugin_log::Log::new()
}
"#;

const PLUGINS_AUTH: &str = r#"use fornthulani::{Request, Server, ThulaniError};
use fornthulani_plugin_auth::prelude::*;
use fornthulani_plugin_orm::Model;

use crate::models::user::User;

pub fn init_from_server(server: Server, jwt: Jwt) -> Server {
    let cfg = match server.app_config::<crate::config::Config>() {
        Some(c) => c.clone(),
        None => {
            eprintln!("[auth] no app config on server");
            return server;
        }
    };

    let hasher = PasswordHasher::new();

    server
        .with_middleware(RateLimit::per_minute(cfg.auth.rate_per_minute))
        .with_middleware(Provide(hasher))
        .with_middleware(Provide(jwt))
}

/// The app's JWT signer/verifier, built once from `[auth]` + `JWT_SECRET`.
pub fn jwt() -> Jwt {
    static JWT: std::sync::OnceLock<Jwt> = std::sync::OnceLock::new();
    JWT.get_or_init(|| {
        let cfg = &crate::config::get().auth;
        Jwt::new(cfg.jwt_secret.as_bytes())
            .expect("JWT_SECRET is checked at startup")
            .issuer(&cfg.issuer)
            .audience(&cfg.audience)
            .ttl(std::time::Duration::from_secs(cfg.token_ttl_secs))
    })
    .clone()
}

/// Route middleware: `401` unless a valid `Authorization: Bearer` token.
pub fn required() -> JwtAuth<NoClaims> {
    JwtAuth::<NoClaims>::new(jwt())
}

/// The signed-in user (on a route with `required()`). `401` without a
/// valid token or when the user no longer exists.
pub fn user(req: &Request) -> Result<User, ThulaniError> {
    let claims = req.claims::<NoClaims>()?;
    let id: i64 = claims
        .sub
        .as_deref()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| ThulaniError::Unauthorized("invalid subject".into()))?;
    User::find(id)?.ok_or_else(|| ThulaniError::Unauthorized("unknown user".into()))
}
"#;

/// `src/db.rs` for the chosen driver (only that driver is compiled in).
fn db_rs(db: DbKind) -> String {
    let (import, open) = match db {
        DbKind::Sqlite => (
            "SqliteConnection",
            "Db::set(SqliteConnection::open(&db.url)?);",
        ),
        DbKind::Postgres => (
            "PgConnection",
            "Db::set(
        PgConnection::builder(&db.url)
            .max_connections(db.max_connections)
            .checkout_timeout(Duration::from_secs(10))
            .statement_timeout_ms(db.statement_timeout_ms)
            .connect()?,
    );",
        ),
        DbKind::Mysql => (
            "MysqlConnection",
            "Db::set(
        MysqlConnection::builder(&db.url)
            .max_connections(db.max_connections)
            .checkout_timeout(Duration::from_secs(10))
            .statement_timeout_ms(db.statement_timeout_ms)
            .connect()?,
    );",
        ),
    };
    render(
        r#"use crate::config::Config;
use fornthulani_plugin_orm::{Db, OrmError, OrmResult, __IMPORT__};
#[allow(unused_imports)]
use std::time::Duration;

/// Open the connection pool described by `[database]` / `DATABASE_URL`.
pub fn connect(cfg: &Config) -> OrmResult<()> {
    let db = &cfg.database;
    if db.driver != "__DRIVER__" {
        return Err(OrmError::Invalid(format!(
            "this app was built for `__DRIVER__`, but the config says `{}`: \
             enable that feature of fornthulani-plugin-orm in Cargo.toml and update src/db.rs",
            db.driver
        )));
    }
    if db.url.is_empty() {
        return Err(OrmError::Invalid("DATABASE_URL is not set (see .env)".into()));
    }
    __OPEN__
    fornthulani_plugin_orm::register_validation_rules();
    Ok(())
}
"#,
        &[("IMPORT", import), ("OPEN", open), ("DRIVER", db.driver())],
    )
}

const MIGRATIONS_MOD: &str = r#"use fornthulani_plugin_orm::{Migration, Migrator};

// fornthulani:migration-mods
pub mod m20260101000001_create_users_table;

pub fn all() -> Vec<Migration> {
    let mut all = vec![
        // fornthulani:migration-list
        Migration::new(
            "20260101000001_create_users_table",
            m20260101000001_create_users_table::up,
            m20260101000001_create_users_table::down,
        ),
    ];
    // tables for background jobs (`jobs`, `job_batches`)
    all.extend(fornthulani_plugin_jobs::migrations());
    all
}

/// Migrations + seeders, for `cargo run -- migrate --seed` / `db:seed`.
pub fn migrator() -> Migrator {
    Migrator::new(all()).seeders(crate::seeders::all())
}
"#;

const MIGRATION_CREATE_USERS: &str = r#"use fornthulani_plugin_orm::{Executor, OrmResult, Schema};

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::create(db, "users", |t| {
        t.id();
        t.string("email", 255).unique();
        t.string("password_hash", 255);
        t.timestamps();
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::drop_if_exists(db, "users")
}
"#;

const SEEDERS: &str = r#"//! Seed data (`cargo run -- db:seed`, or `migrate --seed`).

use fornthulani_plugin_auth::prelude::PasswordHasher;
use fornthulani_plugin_orm::{Executor, Model, OrmError, OrmResult, Query, Seeder, is_production};
use serde_json::json;

use crate::models::user::User;

pub fn all() -> Vec<Box<dyn Seeder>> {
    vec![Box::new(DemoUserSeeder)]
}

/// A login for local testing. Never runs in production: a well-known
/// password on a live server is an open door.
pub struct DemoUserSeeder;

impl Seeder for DemoUserSeeder {
    fn run(&self, db: &dyn Executor) -> OrmResult<()> {
        if is_production() || crate::config::get().server.production {
            return Err(OrmError::Invalid(
                "DemoUserSeeder is for development only (APP_ENV=production)".into(),
            ));
        }
        if Query::new(User::TABLE)
            .where_eq("email", "demo@example.com")
            .exists_on(db)?
        {
            return Ok(());
        }
        let phc = PasswordHasher::new()
            .hash("hunter2hunter2")
            .map_err(|e| OrmError::Db(format!("hash: {e}")))?;
        User::create_on(db, &json!({ "email": "demo@example.com", "password_hash": phc }))?;
        Ok(())
    }
}
"#;

const CONFIG_ORM: &str = r#"use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub server: ServerSection,
    pub logging: LoggingConfig,
    pub cors: CorsConfig,
    pub database: DatabaseConfig,
    pub auth: AuthConfig,
    pub jobs: fornthulani_plugin_jobs::JobsConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ServerSection {
    pub host: String,
    pub port: u16,
    pub production: bool,
    pub max_body_bytes: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LoggingConfig {
    pub app_log: String,
    pub to_stdout: bool,
    pub channels: Vec<LoggingChannel>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoggingChannel {
    pub name: String,
    pub path: String,
    #[serde(default = "default_mirror")]
    pub mirror_to_app: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DatabaseConfig {
    pub driver: String,
    pub url: String,
    pub max_connections: usize,
    pub statement_timeout_ms: u64,
}

#[derive(Clone, Deserialize)]
#[serde(default)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub csrf_secret: String,
    pub api_key: String,
    pub issuer: String,
    pub audience: String,
    pub token_ttl_secs: u64,
    pub rate_per_minute: u32,
    pub login_rate_per_minute: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CorsConfig {
    pub allowed_origins: Vec<String>,
}

fn default_mirror() -> bool { true }

/// Secrets are never printed, even by `{:?}`.
impl std::fmt::Debug for AuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthConfig")
            .field("jwt_secret", &"<redacted>")
            .field("csrf_secret", &"<redacted>")
            .field("api_key", &"<redacted>")
            .field("issuer", &self.issuer)
            .field("audience", &self.audience)
            .field("token_ttl_secs", &self.token_ttl_secs)
            .finish()
    }
}

impl Default for ServerSection {
    fn default() -> Self {
        Self { host: "127.0.0.1".into(), port: 8080, production: false, max_body_bytes: 1024 * 1024 }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self { app_log: "storage/logs/app.log".into(), to_stdout: true, channels: Vec::new() }
    }
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            driver: "sqlite".into(),
            url: "app.db".into(),
            max_connections: 10,
            statement_timeout_ms: 5_000,
        }
    }
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            jwt_secret: String::new(),
            csrf_secret: String::new(),
            api_key: String::new(),
            issuer: "app".into(),
            audience: "app-api".into(),
            token_ttl_secs: 900,
            rate_per_minute: 300,
            login_rate_per_minute: 5,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let mut cfg = match std::fs::read_to_string("fornthulani.toml") {
            Ok(raw) => toml::from_str(&raw).map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e.to_string()),
        };
        cfg.apply_env();
        cfg.check()?;
        Ok(cfg)
    }

    /// Refuse to start with unsafe settings.
    fn check(&self) -> Result<(), String> {
        if self.auth.jwt_secret.len() < 32 {
            return Err("JWT_SECRET must be at least 32 bytes (see .env)".into());
        }
        if self.server.production && self.database.url.contains(":secret@") {
            return Err("DATABASE_URL still has the example password".into());
        }
        Ok(())
    }

    fn apply_env(&mut self) {
        if let Some(v) = env("APP_ENV") {
            self.server.production = matches!(v.to_ascii_lowercase().as_str(), "production" | "prod");
        }
        if let Some(v) = env("HOST") { self.server.host = v; }
        if let Some(p) = env("PORT").and_then(|p| p.parse().ok()) {
            self.server.port = p;
        }
        if let Some(v) = env("LOGGING_APP_LOG") { self.logging.app_log = v; }
        if let Some(v) = env("CORS_ALLOWED_ORIGINS") {
            self.cors.allowed_origins =
                v.split(',').map(str::trim).filter(|o| !o.is_empty()).map(String::from).collect();
        }
        if let Some(v) = env("DATABASE_DRIVER") { self.database.driver = v; }
        if let Some(v) = env("DATABASE_URL") { self.database.url = v; }
        if let Some(v) = env("JWT_SECRET") { self.auth.jwt_secret = v; }
        if let Some(v) = env("CSRF_SECRET") { self.auth.csrf_secret = v; }
        if let Some(v) = env("API_KEY") { self.auth.api_key = v; }
    }
}

pub fn get() -> &'static Config {
    static CONFIG: OnceLock<Config> = OnceLock::new();
    CONFIG.get_or_init(|| match Config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("fatal: cannot load configuration: {e}");
            std::process::exit(1);
        }
    })
}
"#;

const CONFIG_PLAIN: &str = r#"use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub server: ServerSection,
    pub logging: LoggingConfig,
    pub cors: CorsConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ServerSection {
    pub host: String,
    pub port: u16,
    pub production: bool,
    pub max_body_bytes: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LoggingConfig {
    pub app_log: String,
    pub to_stdout: bool,
    pub channels: Vec<LoggingChannel>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoggingChannel {
    pub name: String,
    pub path: String,
    #[serde(default = "default_mirror")]
    pub mirror_to_app: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CorsConfig {
    pub allowed_origins: Vec<String>,
}

fn default_mirror() -> bool { true }

impl Default for ServerSection {
    fn default() -> Self {
        Self { host: "127.0.0.1".into(), port: 8080, production: false, max_body_bytes: 1024 * 1024 }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self { app_log: "storage/logs/app.log".into(), to_stdout: true, channels: Vec::new() }
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let mut cfg = match std::fs::read_to_string("fornthulani.toml") {
            Ok(raw) => toml::from_str(&raw).map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e.to_string()),
        };
        cfg.apply_env();
        Ok(cfg)
    }

    fn apply_env(&mut self) {
        if let Some(v) = env("APP_ENV") {
            self.server.production = matches!(v.to_ascii_lowercase().as_str(), "production" | "prod");
        }
        if let Some(v) = env("HOST") { self.server.host = v; }
        if let Some(p) = env("PORT").and_then(|p| p.parse().ok()) {
            self.server.port = p;
        }
        if let Some(v) = env("LOGGING_APP_LOG") { self.logging.app_log = v; }
        if let Some(v) = env("CORS_ALLOWED_ORIGINS") {
            self.cors.allowed_origins =
                v.split(',').map(str::trim).filter(|o| !o.is_empty()).map(String::from).collect();
        }
    }
}

pub fn get() -> &'static Config {
    static CONFIG: OnceLock<Config> = OnceLock::new();
    CONFIG.get_or_init(|| match Config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("fatal: cannot load configuration: {e}");
            std::process::exit(1);
        }
    })
}
"#;

/// Minimal `.env` support (no extra dependency, no `unsafe set_var`):
/// `KEY=value` lines, `#` comments, optional quotes. A real environment
/// variable always wins over `.env`.
const DOTENV: &str = r#"
fn env(key: &str) -> Option<String> {
    if let Ok(v) = std::env::var(key) {
        return Some(v);
    }
    static DOTENV: OnceLock<Vec<(String, String)>> = OnceLock::new();
    DOTENV
        .get_or_init(|| {
            let raw = std::fs::read_to_string(".env").unwrap_or_default();
            raw.lines()
                .filter_map(|line| {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') {
                        return None;
                    }
                    let line = line.strip_prefix("export ").unwrap_or(line);
                    let (k, v) = line.split_once('=')?;
                    let v = v.trim();
                    let v = v
                        .strip_prefix('"')
                        .and_then(|x| x.strip_suffix('"'))
                        .or_else(|| v.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')))
                        .unwrap_or(v);
                    Some((k.trim().to_string(), v.to_string()))
                })
                .collect()
        })
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .filter(|v| !v.is_empty())
}
"#;
