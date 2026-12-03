# fornthulani: the complete guide

All chapters of the documentation in one file. The chapters are also available separately, starting at [README.md](README.md).

## Table of contents

- [1. Installation](#1-installation)
- [2. Your first API in 10 minutes](#2-your-first-api-in-10-minutes)
- [3. Project structure](#3-project-structure)
- [4. Configuration and secrets](#4-configuration-and-secrets)
- [5. Routing](#5-routing)
- [6. Controllers, requests and responses](#6-controllers-requests-and-responses)
- [7. Validation](#7-validation)
- [8. Database and models](#8-database-and-models)
- [9. Migrations and seeders](#9-migrations-and-seeders)
- [10. Authentication](#10-authentication)
- [11. Authorization with policies](#11-authorization-with-policies)
- [12. Security](#12-security)
- [13. Observers and model events](#13-observers-and-model-events)
- [14. Jobs, queues and scheduling](#14-jobs-queues-and-scheduling)
- [15. Logging](#15-logging)
- [16. Using it with Vue.js (or any frontend)](#16-using-it-with-vuejs-or-any-frontend)
- [17. Testing](#17-testing)
- [18. Deployment](#18-deployment)
- [19. Large projects and microservices](#19-large-projects-and-microservices)
- [20. Writing plugins](#20-writing-plugins)
- [21. Troubleshooting](#21-troubleshooting)
- [22. Coming from Laravel](#22-coming-from-laravel)
- [23. Complete example: a task board API, from zero to production](#23-complete-example-a-task-board-api-from-zero-to-production)
- [24. Model field types](#24-model-field-types)
- [25. Reference: schema and migrations](#25-reference-schema-and-migrations)
- [26. Reference: models and queries](#26-reference-models-and-queries)
- [27. Reference: validation](#27-reference-validation)
- [28. Reference: HTTP (requests, responses, routing, server)](#28-reference-http-requests-responses-routing-server)
- [29. Reference: authentication and security](#29-reference-authentication-and-security)
- [30. Reference: jobs, queues and scheduling](#30-reference-jobs-queues-and-scheduling)
- [31. Reference: policies and observers](#31-reference-policies-and-observers)
- [32. Reference: configuration and commands](#32-reference-configuration-and-commands)
- [33. Glossary](#33-glossary)

# 1. Installation

You need three things: Rust, the `fornthulani` command, and (optionally) a
database server. SQLite needs nothing extra, so you can start with it and
switch later.

## 1.1 Install Rust

fornthulani needs **Rust 1.89 or newer** (edition 2024).

Linux and macOS:

```sh
$ curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
$ source "$HOME/.cargo/env"
$ rustc --version        # rustc 1.89.0 or newer
```

Windows: download and run `rustup-init.exe` from <https://rustup.rs>,
and accept the "Visual Studio C++ build tools" prompt.

Already have Rust? Update it:

```sh
$ rustup update stable
```

On Linux you also need a C compiler (SQLite is compiled from source):
`sudo apt install build-essential` (Debian/Ubuntu) or
`sudo dnf groupinstall "Development Tools"` (Fedora).

## 1.2 Install the `fornthulani` command

From the folder that contains this workspace (the one with `fornthulani/`,
`fornthulani-gen/`, `fornthulani-plugin-orm/`, ...):

```sh
$ cargo install --path fornthulani-gen --force
$ fornthulani --help
```

You should see the commands `new` and `generate` (aliases `g` and `make`).
Run the install again after you update the workspace.

> Where do generated apps find the framework? By default a new app expects
> the framework at `../fornthulani` (next to the app). If you create apps
> somewhere else, pass `--fornthulani-path /full/path/to/fornthulani`. Once the
> crates are published, `--fornthulani-version 0.2` uses crates.io instead.

## 1.3 Pick a database

| Database | Good for | What to install |
|---|---|---|
| SQLite | learning, small services, tests | nothing |
| PostgreSQL 12+ | most production APIs | a PostgreSQL server |
| MySQL 8+ / MariaDB 10.5+ | teams already using MySQL | a MySQL or MariaDB server |

Create a database and a user for PostgreSQL:

```sh
$ sudo -u postgres psql -c "CREATE USER shop WITH PASSWORD 'change-me';"
$ sudo -u postgres psql -c "CREATE DATABASE shop OWNER shop;"
```

For MySQL / MariaDB:

```sh
$ sudo mysql -e "CREATE DATABASE shop CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
                 CREATE USER 'shop'@'localhost' IDENTIFIED BY 'change-me';
                 GRANT ALL ON shop.* TO 'shop'@'localhost';"
```

Prefer Docker? One line each:

```sh
$ docker run -d --name pg -e POSTGRES_USER=shop -e POSTGRES_PASSWORD=change-me -p 5432:5432 postgres:16
$ docker run -d --name maria -e MARIADB_USER=shop -e MARIADB_PASSWORD=change-me \
    -e MARIADB_DATABASE=shop -e MARIADB_ROOT_PASSWORD=root -p 3306:3306 mariadb:11
```

## 1.4 Editor

Any editor works. VS Code with the **rust-analyzer** extension gives you
autocompletion, inline errors and "go to definition" into the framework,
which is the fastest way to learn the API.

## 1.5 Check everything

```sh
$ cd /tmp && fornthulani new hello --fornthulani-path /path/to/workspace/fornthulani
$ cd hello && cargo run
listening on http://127.0.0.1:8080 (development)
```

In a second terminal:

```sh
$ curl localhost:8080/hello
{"message":"hello, fornthulani","from":"fornthulani"}
```

The first build downloads and compiles dependencies and takes a minute or
two; later builds take seconds.

Next: [Your first API in 10 minutes](#2-your-first-api-in-10-minutes).

---

# 2. Your first API in 10 minutes

We will build a small blog API:

- users log in and get a token,
- anyone can read posts,
- signed-in users can write posts,
- only the author of a post can edit or delete it,
- a welcome email job runs in the background when a user is created.

Every step shows the command and what you should see.

## Step 1: create the project

```sh
$ fornthulani new blog --db sqlite
created blog (API + sqlite + auth + logging)
$ cd blog
```

`--db` can be `sqlite`, `postgres` or `mysql` (`mariadb` works too). You
get a complete, compiling project: config, a `users` table, JWT login,
logging, CORS, policies, observers, jobs, and freshly generated secrets in
`.env`.

Using PostgreSQL or MySQL? Open `.env` and set the URL of the database you
created in chapter 1:

```sh
DATABASE_URL=postgres://shop:change-me@127.0.0.1:5432/shop
# or
DATABASE_URL=mysql://shop:change-me@127.0.0.1:3306/shop
```

## Step 2: create the database tables and run

```sh
$ cargo run -- migrate --seed
Migrated: 00000000000001_create_jobs_tables
Migrated: 00000000000002_add_job_chains
Migrated: 20260101000001_create_users_table
Seeded: DemoUserSeeder

$ cargo run
listening on http://127.0.0.1:8080 (development)
```

`--seed` created a demo user (development only):
`demo@example.com` / `hunter2hunter2`.

Leave the server running and open a **second terminal** in the same folder:

```sh
$ ./curl.sh
...
Passed: 10  Failed: 0
```

`curl.sh` is a smoke test that comes with every project.

## Step 3: log in

```sh
$ curl -s -X POST localhost:8080/login \
    -H 'content-type: application/json' \
    -d '{"email":"demo@example.com","password":"hunter2hunter2"}'
{"expires_in":900,"token":"eyJhbGciOi...","token_type":"Bearer"}
```

Save the token in a variable so the next commands are short (`jq` is a
small JSON tool: `sudo apt install jq` or `brew install jq`):

```sh
$ TOKEN=$(curl -s -X POST localhost:8080/login -H 'content-type: application/json' \
    -d '{"email":"demo@example.com","password":"hunter2hunter2"}' | jq -r .token)
$ curl -s localhost:8080/me -H "Authorization: Bearer $TOKEN"
{"created_at":"2026-01-01T10:00:00Z","email":"demo@example.com","id":1,"updated_at":"..."}
```

The password hash is never in the output: the `User` model lists it in
`HIDDEN`.

## Step 4: add posts

Stop the server (Ctrl+C) and generate a full resource:

```sh
$ fornthulani g resource Post title:string body:text? published:bool --owned
added resource Post -> /posts
  policy src/policies/post_policy.rs
  migration 20260115093000_create_posts_table
  cargo run -- migrate && cargo run
```

That one command wrote:

| File | What it is |
|---|---|
| `src/models/post.rs` | the `Post` model (`FILLABLE` = title, body, published) |
| `src/migrations/m..._create_posts_table.rs` | the table, with `user_id` linked to `users` |
| `src/requests/post.rs` | validation for create (`StorePost`) and update (`UpdatePost`) |
| `src/controllers/post.rs` | `index`, `show`, `store`, `update`, `destroy` |
| `src/routes/post.rs` | the 6 routes; writes need a token |
| `src/policies/post_policy.rs` | who may do what (`--owned`: only the author edits/deletes) |

Field types: `string`, `text`, `email`, `integer`, `bigint`, `float`, `decimal`,
`bool`, `date`, `datetime`, `json`, `uuid` and `foreign` (for `<name>_id`
columns linked to `<plural name>.id`). See
[docs/24-model-types.md](#24-model-field-types) for what each one becomes.
Add `?` to make a field optional (nullable), like `body:text?`.

Run the new migration and start again:

```sh
$ cargo run -- migrate
Migrated: 20260115093000_create_posts_table
$ cargo run
```

## Step 5: use the posts API

In the second terminal:

```sh
# create (needs the token)
$ curl -s -X POST localhost:8080/posts -H "Authorization: Bearer $TOKEN" \
    -H 'content-type: application/json' -d '{"title":"Hello world"}'
{"body":null,"created_at":"...","id":1,"published":false,"title":"Hello world","updated_at":"...","user_id":1}

# list (public), with paging and sorting
$ curl -s 'localhost:8080/posts?page=1&per_page=10&sort=-created_at'
{"data":[{...}],"meta":{"last_page":1,"page":1,"per_page":10,"total":1}}

# show one
$ curl -s localhost:8080/posts/1

# update only some fields
$ curl -s -X PATCH localhost:8080/posts/1 -H "Authorization: Bearer $TOKEN" \
    -H 'content-type: application/json' -d '{"published":true}'

# delete
$ curl -s -X DELETE localhost:8080/posts/1 -H "Authorization: Bearer $TOKEN" -i | head -1
HTTP/1.1 204 No Content
```

Now try what an attacker would try:

```sh
# no token
$ curl -s -X POST localhost:8080/posts -H 'content-type: application/json' -d '{"title":"x"}'
{"message":"missing bearer token"}                       # 401

# invalid data
$ curl -s -X POST localhost:8080/posts -H "Authorization: Bearer $TOKEN" \
    -H 'content-type: application/json' -d '{"title":""}'
{"errors":{"title":["The title field is required."]},"message":"The title field is required."}   # 422

# try to create a post "as" another user
$ curl -s -X POST localhost:8080/posts -H "Authorization: Bearer $TOKEN" \
    -H 'content-type: application/json' -d '{"title":"x","user_id":999}'
{..., "user_id":1}                                       # the owner always comes from the token
```

And if you edit a post that belongs to someone else you get
`403 {"message":"forbidden: This action is unauthorized."}`.

## Step 6: see the background job

When the demo user was created, `UserObserver::created`
(`src/observers/user_observer.rs`) queued a `SendWelcomeEmail` job.
Run the worker once:

```sh
$ cargo run -- queue:status
queue      pending  running  succeeded   failed  done/hour
mail             1        0          0        0          0
$ cargo run -- queue:work --once
[...] INFO  welcome email to user 1 (job 1, attempt 1)
processed 1 (succeeded 1, retried 0, failed 0)
```

In real life you run `cargo run -- queue:work` (without `--once`) as a
second, long-running process next to the API.

## Step 7: what to change first

1. `src/policies/post_policy.rs`: your authorization rules.
2. `src/requests/post.rs`: tighten validation, e.g. `max:120` on the title.
3. `src/models/post.rs`: add relations (`author`, `comments`).
4. `fornthulani.toml`: set `[cors] allowed_origins` if a browser app will call the API.
5. `src/jobs/send_welcome_email.rs`: plug in your real mailer.

You now have the full loop: **generate, migrate, run, call**. The next
chapters explain each part in detail. If you prefer to learn with a
bigger, complete project first, follow the
[taskboard tutorial](#23-complete-example-a-task-board-api-from-zero-to-production).

Next: [Project structure](#3-project-structure).

---

# 3. Project structure

A project created with `fornthulani new blog --db sqlite`:

```
blog/
├── Cargo.toml              dependencies (framework + plugins)
├── fornthulani.toml        settings, committed, NO secrets
├── .env                    secrets for this machine, gitignored, mode 0600
├── .env.example            the same keys without values, committed
├── curl.sh                 smoke test: ./curl.sh while the server runs
├── README.md
├── storage/logs/           app.log, auth.log, db.log
└── src/
    ├── main.rs             startup + commands (serve, migrate, queue:work, ...)
    ├── app.rs              builds the router
    ├── config.rs           typed config: env > .env > fornthulani.toml > defaults
    ├── db.rs               opens the database pool
    ├── seeders.rs          seed data (`migrate --seed`, `db:seed`)
    ├── routes/             URL -> controller, per feature
    │   ├── mod.rs          registers every route file
    │   ├── hello.rs        GET /hello, POST /echo
    │   └── auth.rs         POST /login, GET /me
    ├── controllers/        HTTP handlers (thin: validate, authorize, call, respond)
    ├── requests/           validation rules (form requests)
    ├── models/             database models (User, ...)
    ├── migrations/         table changes, in time order
    ├── policies/           authorization rules (who may do what)
    ├── observers/          code that runs on create/update/delete of a model
    ├── jobs/               background jobs + the schedule
    ├── services/           business logic without HTTP (reusable, easy to test)
    └── plugins/            middleware wiring: logging, CORS, auth, rate limits
```

A project without `--db` has only `main.rs`, `app.rs`, `config.rs`,
`routes/`, `controllers/`, `services/` and `plugins/`.

## How a request flows

```
client ──HTTP──> server (strict parser, limits, timeouts)
                   │
                   ├─ global middleware   plugins/mod.rs: logging, CORS, rate limit, JSON errors
                   │
                   ├─ router              routes/*.rs: match method + path
                   │
                   ├─ route middleware    e.g. .with(auth::required())  -> 401
                   │
                   └─ controller          controllers/*.rs
                         ├─ req.validated()?          -> 422
                         ├─ policies::authorize(..)?  -> 401 / 403
                         ├─ Model / service calls     -> 404 / 409
                         │     └─ observers run, jobs get queued
                         └─ Ok(Response::json(..))
```

Every `?` turns an error into the right HTTP status with a JSON body
`{"message": "..."}`. Internal errors (database down, a bug) answer
`500 {"message":"Internal Server Error"}`; the details only go to the log.

## Startup (`src/main.rs`)

```rust
let cfg = config::get();            // load + check config (fails on a weak JWT secret)
db::connect(cfg)?;                  // open the pool
observers::register();              // model observers
policies::register();               // authorization rules
jobs::boot(cfg);                    // job types + queue config

match first argument {
    none | "serve"         => start the HTTP server
    "migrate*" | "db:*"    => migrations and seeders
    "queue:*" | "schedule:*" => worker and scheduler
}
```

The same binary is the API, the migration tool, the queue worker and the
scheduler. In production you deploy one file and start it with different
arguments.

## Where does my code go?

| You want to... | Put it in |
|---|---|
| add an endpoint | `routes/<feature>.rs` + `controllers/<feature>.rs` (`fornthulani g route orders`) |
| check input | `requests/<feature>.rs` (`fornthulani g request Order total:float`) |
| talk to the database | `models/` (`fornthulani g model Order total:float`) |
| decide who may do something | `policies/` (`fornthulani g policy Order`) |
| react when data changes | `observers/` (`fornthulani g observer Order`) |
| do slow work later | `jobs/` (`fornthulani g job SendInvoice`) |
| business rules used in several places | `services/` (`fornthulani g service billing`) |
| something for every request | `plugins/` (`fornthulani g plugin request_timer`) |

The generator adds the `pub mod` lines and the registration for you.
Lines like `// fornthulani:policy-register` are **markers** the generator
writes before; keep them.

## All generator commands

```sh
fornthulani new <name> [--db sqlite|postgres|mysql]
fornthulani g route <name>          # GET /<name> + controller
fornthulani g controller <name>
fornthulani g service <name>
fornthulani g plugin <name>         # middleware
fornthulani g model <Name> field:type ...
fornthulani g migration <name>      # empty migration
fornthulani g request <Name> field:type ...
fornthulani g resource <Name> field:type ... [--owned]
fornthulani g policy <Name>
fornthulani g observer <Name>
fornthulani g job <Name>
fornthulani g package <name>        # a reusable plugin crate
```

`g` can also be written `generate` or `make`.

Next: [Configuration and secrets](#4-configuration-and-secrets).

---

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

Next: [Routing](#5-routing).

---

# 5. Routing

A route connects an HTTP method and a path to a controller function.
Routes live in `src/routes/<feature>.rs`, one file per feature, and every
file is registered in `src/routes/mod.rs`.

## 5.1 Your first route

```sh
$ fornthulani g route orders
```

creates `src/routes/orders.rs` and `src/controllers/orders.rs` and wires
them in:

```rust
// src/routes/orders.rs
use fornthulani::Router;

use crate::controllers::orders;

pub fn register(router: &mut Router) {
    router.get("/orders", orders::index).name("orders.index");
}
```

```rust
// src/routes/mod.rs
pub mod auth;
pub mod hello;
pub mod orders;          // added by the generator

pub fn register(router: &mut Router, jwt: Jwt) {
    hello::register(router);
    orders::register(router); // added by the generator
    auth::register(router, jwt);
}
```

## 5.2 Methods

```rust
router.get("/orders", orders::index);
router.post("/orders", orders::store);
router.put("/orders/:id", orders::update);
router.patch("/orders/:id", orders::update);
router.delete("/orders/:id", orders::destroy);
```

- A path that exists with another method answers `405 Method Not Allowed`
  with an `Allow` header.
- An unknown path answers `404 {"message":"Not Found"}`.

## 5.3 Route parameters

A segment that starts with `:` is a parameter:

```rust
router.get("/users/:user_id/orders/:id", orders::show);
```

```rust
pub fn show(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let user_id: i64 = params.parse("user_id")?; // "abc" -> 400 invalid `user_id`
    let id: i64 = params.parse("id")?;
    let slug = params.get("slug");              // Option<&str>, no parsing
    // ...
}
```

`params.parse::<T>()` works for any type that implements `FromStr`
(`i64`, `u32`, `uuid::Uuid`, ...). A bad value answers `400` and the bad
value is never echoed back to the client.

Paths are matched exactly and case-sensitively, after the server has
cleaned them: `//orders`, `/orders/../admin` or encoded slashes (`%2F`)
cannot sneak around a route.

## 5.4 Query strings

```rust
// GET /orders?page=2&status=paid
let page: u64 = req.query_param("page").and_then(|p| p.parse().ok()).unwrap_or(1);
let status = req.query_param("status");          // Option<String>, decoded
let all: Vec<(String, String)> = req.query();    // every pair, in order
```

## 5.5 Route middleware: `.with()`

Attach middleware to one route. It runs before the controller and can stop
the request:

```rust
use crate::plugins::auth;
use fornthulani_plugin_auth::prelude::RateLimit;

router
    .post("/orders", orders::store)
    .with(auth::required())               // 401 without a valid token
    .with(RateLimit::per_minute(30))      // 429 after 30 per minute per IP
    .name("orders.store");
```

Middleware attached with `.with()` runs in the order you write it, after
the global middleware from `src/plugins/mod.rs`.

## 5.6 Named routes

`.name("orders.store")` gives a route a name. You can look up the pattern
later with `router.path_for("orders.store")`, which is handy in tests and
for building links.

## 5.7 Groups and API versions

```rust
// src/routes/mod.rs
pub fn register(router: &mut Router, jwt: Jwt) {
    router.group("/api/v1", |r| {
        hello::register(r);
        orders::register(r);   // now GET /api/v1/orders
        auth::register(r, jwt);
    });
}
```

Groups can be nested (`/api` then `/v1`). When you need a breaking change,
add a `/api/v2` group next to `/api/v1` and keep both running until all
clients have moved.

The generator makes groups for you when you give a folder:

```sh
fornthulani g resource admin/Order total:decimal   # /admin/orders
fornthulani g route admin/stats                    # GET /admin/stats
```

Both go into one file, `src/routes/admin/mod.rs`:

```rust
pub fn register(router: &mut Router) {
    router.group("/admin", |router| {
        order::register(router);   // /admin/orders, names admin.orders.*
        stats::register(router);   // /admin/stats, name admin.stats
        // fornthulani:group-register
    });
}
```

`src/routes/mod.rs` calls `admin::register(router)` once. Keep the
`// fornthulani:group-register` line: new routes of the folder are added
above it. All the rules are in
[chapter 32](#generating-into-folders).

## 5.8 Resource routes

`fornthulani g resource Order ...` writes the five REST routes for you
(see chapter 8). You can also use the builder by hand:

```rust
use fornthulani::Resource;

router.resource(
    "/orders",
    Resource::new()
        .index(orders::index)     // GET    /orders
        .store(orders::store)     // POST   /orders
        .show(orders::show)       // GET    /orders/:id
        .update(orders::update)   // PUT and PATCH /orders/:id
        .destroy(orders::destroy) // DELETE /orders/:id
);
```

Leave out the ones you do not need. The generated resource files list the
routes one by one instead, because then each line can get its own
`.with(...)` (public reads, protected writes).

## 5.9 Listing routes

There is no route-list command yet. Every route is in `src/routes/`, one
file per feature, so `grep -rn '\.get(\|\.post(\|\.put(\|\.patch(\|\.delete(' src/routes`
gives you the full list.

Next: [Controllers, requests and responses](#6-controllers-requests-and-responses).

---

# 6. Controllers, requests and responses

A controller is a plain function:

```rust
pub fn show(req: &Request, params: &Params) -> Result<Response, ThulaniError>
```

No traits, no macros, no async. It gets the request and the route
parameters and returns either a response or an error. Every `?` inside it
turns a failure into the right HTTP answer.

Keep controllers **thin**: read input, check permissions, call a model or
a service, return JSON. Business rules go into `src/services/` (chapter 19).

## 6.1 A complete controller

```rust
use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_orm::Model;
use fornthulani_plugin_policy::Ability;
use fornthulani_plugin_validate::ValidateExt;

use crate::models::order::Order;
use crate::policies;
use crate::requests::order::UpdateOrder;

/// PATCH /orders/:id
pub fn update(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let mut order = Order::find_or_fail(params.parse("id")?)?; // 400 / 404
    policies::authorize(req, Ability::Update, &order)?;        // 401 / 403
    let input: UpdateOrder = req.validated()?;                 // 415 / 400 / 422
    order.update(&input)?;                                     // observers run here
    Ok(order.json_response(Status::OK))                        // 200 + JSON
}
```

## 6.2 Reading the request

| What | Code | Result |
|---|---|---|
| a header | `req.header("x-tenant")` | `Option<&str>`, case-insensitive |
| the bearer token | `req.bearer_token()` | `Option<&str>` |
| content type | `req.media_type()` | `Some("application/json")` |
| one query value | `req.query_param("page")` | `Option<String>` |
| all query values | `req.query()` | `Vec<(String, String)>` |
| JSON body | `req.json::<T>()?` | needs `use fornthulani_plugin_json_body::JsonBody;` |
| validated input | `req.validated::<T>()?` | chapter 7 |
| method, path | `req.method`, `req.path` | `String` |
| client address | `req.remote_addr` | `Option<SocketAddr>` |
| request id | `req.id` | also sent back as `X-Request-Id` |
| signed-in user | `crate::plugins::auth::user(req)?` | chapter 10 |

`req.json()` answers `415` if the `Content-Type` is not JSON and `400` if
the body is empty or broken. Add `#[serde(deny_unknown_fields)]` to the
struct to refuse unknown keys too. For anything a user sends, prefer
`req.validated()`: it also checks the values.

## 6.3 Building the response

```rust
Response::json(Status::OK, &value)                 // any Serialize type
Response::json(Status::CREATED, &json!({"id": 7}))
Response::empty(Status::NO_CONTENT)                // 204, no body
Response::json_message(Status::ACCEPTED, "queued") // {"message":"queued"}
Response::text(Status::OK, "pong")                 // text/plain
Response::msgpack(Status::OK, &value)              // application/msgpack

Response::json(Status::OK, &value)
    .header("Cache-Control", "no-store")           // extra headers
```

Models have shortcuts: `order.json_response(Status::OK)` and
`page.json_response()` for paginated lists. They use the model's `HIDDEN`
list, so a password hash can never end up in a response.

Status constants: `OK` `CREATED` `ACCEPTED` `NO_CONTENT` `BAD_REQUEST`
`UNAUTHORIZED` `FORBIDDEN` `NOT_FOUND` `METHOD_NOT_ALLOWED` `CONFLICT`
`PAYLOAD_TOO_LARGE` `UNSUPPORTED_MEDIA_TYPE` `UNPROCESSABLE_ENTITY`
`TOO_MANY_REQUESTS` `INTERNAL_SERVER_ERROR` `SERVICE_UNAVAILABLE` and more.

## 6.4 Errors

Return a `ThulaniError` and the framework sends the right status with a
JSON body:

| Error | Status | Client sees |
|---|---|---|
| `BadRequest("...")` | 400 | `{"message":"bad request: ..."}` |
| `Unauthorized("...")` | 401 | `{"message":"unauthorized: ..."}` |
| `Forbidden("...")` | 403 | `{"message":"forbidden: ..."}` |
| `NotFound("...")` | 404 | `{"message":"not found: ..."}` |
| `Conflict("...")` | 409 | `{"message":"conflict: ..."}` |
| `Unprocessable("...")` | 422 | `{"message":"unprocessable: ..."}` |
| `TooManyRequests("...")` | 429 | `{"message":"too many requests: ..."}` |
| `Internal("...")`, `Io(..)` | 500 | `{"message":"Internal Server Error"}` only |
| `Response(Box<Response>)` | any | that exact response |

```rust
if order.status == "shipped" {
    return Err(ThulaniError::Conflict("order already shipped".into()));
}
```

Security note: the text of a 4xx error is shown to the client, so never put
secrets or internal details in it. The text of a 500 is **never** shown: it
goes to the log only. So database errors, file paths and SQL can not leak.

Database errors convert automatically:

| ORM error | Status |
|---|---|
| row not found (`find_or_fail`) | 404 |
| unique or foreign key constraint (e.g. same email twice) | 409 `the request conflicts with existing data` |
| invalid query (e.g. unknown sort column) | 400 `invalid query parameter` |
| `OrmError::Rejected("...")` from your observer or model hook | 422 with your message |
| anything else | 500 (details in the log) |

## 6.5 Services

When the same logic is used in two controllers, a job and a CLI command,
move it out of the controller:

```sh
$ fornthulani g service billing
```

```rust
// src/services/billing.rs
pub fn total_with_tax(net_cents: i64, rate_percent: i64) -> i64 {
    net_cents + net_cents * rate_percent / 100
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds_tax() {
        assert_eq!(super::total_with_tax(1000, 20), 1200);
    }
}
```

Services do not know about HTTP, so they are easy to test (chapter 17).

## 6.6 Other body formats

- `fornthulani-plugin-msgpack-body`: `req.msgpack::<T>()?` and
  `Response::msgpack(..)` for compact binary APIs between services.
- Form posts (`application/x-www-form-urlencoded`) work with
  `req.validated()` and `req.input()` out of the box.
- File downloads: a `stream_get` route can return
  `fornthulani::FileStream::open_within(root, name)`, which refuses paths
  that leave `root`, so `../../etc/passwd` cannot be served.

Next: [Validation](#7-validation).

---

# 7. Validation

Never trust input. In fornthulani you describe the rules once, and
`req.validated()` either gives you a clean, typed struct or answers `422`
with a message per field.

## 7.1 A form request

```sh
$ fornthulani g request Order total:float note:text? paid:bool
```

creates `src/requests/order.rs` with two structs, `StoreOrder` for
`POST` and `UpdateOrder` for `PATCH`:

```rust
use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct StoreOrder {
    pub total: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paid: Option<bool>,     // bools are optional: the column has a default
}

impl FormRequest for StoreOrder {
    fn rules() -> Rules {
        Rules::new()
            .field("total", "required|numeric")
            .field("note", "nullable|string")
            .field("paid", "nullable|boolean")
    }
}
```

The generator writes a starting point. Make the rules stricter for your
business, for example `"required|numeric|min:0|max:100000"`.

Field types for the generator: `string` (adds `max:255`), `text`,
`integer` (or `int`), `float`, `bool` (or `boolean`) and `email` (adds
`email|max:255`). No type means `string`. A `?` at the end (`note:text?`)
makes the field nullable.

Use it in a controller:

```rust
use fornthulani_plugin_validate::ValidateExt;

let input: StoreOrder = req.validated()?;
```

## 7.2 What the client gets on failure

```http
HTTP/1.1 422 Unprocessable Entity
Content-Type: application/json

{
  "message": "The total field is required. (and 1 more error)",
  "errors": {
    "total": ["The total field is required."],
    "paid":  ["The paid field must be true or false."]
  }
}
```

A frontend can show `errors.<field>[0]` under each input (chapter 16).

## 7.3 Safe by default

- **Only declared fields pass.** If someone sends `"is_admin": true` and
  there is no rule for `is_admin`, it is dropped before your struct is
  built. This stops mass assignment.
- **Unknown or broken rules fail closed**: a typo like `requird` makes the
  field invalid instead of silently allowing everything.
- **Regex rules use a linear-time engine**: no catastrophic backtracking.
- The body size is limited by the server (`max_body_bytes`, default 1 MiB).

## 7.4 The rules

Presence: `required` `nullable` `sometimes` `present` `filled`
`prohibited` `accepted` `declined` `bail` `required_if:f,v` `required_unless:f,v`
`required_with:a,b` `required_with_all:a,b` `required_without:a,b`
`required_without_all:a,b`

Types: `string` `integer` `numeric` `boolean` `array` `json`

Formats: `email` `url` `uuid` `ip` `ipv4` `ipv6` `date` `alpha` `alpha_num`
`alpha_dash` `ascii` `lowercase` `uppercase` `regex:pattern`
`not_regex:pattern` `digits:n` `digits_between:a,b` `starts_with:a,b`
`ends_with:a,b`

Size (characters for strings, the value for numbers, items for arrays):
`min:n` `max:n` `size:n` `between:a,b` `gt:x` `gte:x` `lt:x` `lte:x`

Comparison: `in:a,b` `not_in:a,b` `same:field` `different:field`
`confirmed` (`password` must equal `password_confirmation`) `distinct`
`after:date` `after_or_equal:date` `before:date` `before_or_equal:date`

Database: `unique:table,column` `exists:table,column` (section 7.7)

Arrays: `items.*.qty` checks every element.

## 7.5 Create vs update

For `PATCH` you usually want "if the field is sent, check it". Use
`sometimes`:

```rust
impl FormRequest for UpdateOrder {
    fn rules() -> Rules {
        Rules::new()
            .field("total", "sometimes|required|numeric|min:0")
            .field("note", "sometimes|nullable|string")
    }
}
```

The struct fields are `Option<..>` with
`#[serde(skip_serializing_if = "Option::is_none")]`, so `order.update(&input)`
only writes the fields the client sent. `fornthulani g resource` makes both
`StoreX` and `UpdateX` for you.

## 7.6 Custom messages and names

```rust
Rules::new()
    .field("title", "required|string|max:200")
    .message("title.required", "Give your post a title.")
    .attribute("body", "post body")   // "The post body field ..."
```

## 7.7 Unique and exists

```rust
.field("email", "required|email|max:255|unique:users,email")
.field("category_id", "required|integer|exists:categories,id")
```

When editing, ignore the current row (and soft-deleted rows):

```rust
fn rules_for(id: i64) -> Rules {
    Rules::new().field("email", format!("required|email|unique:users,email,{id},id,deleted_at,NULL"))
}
```

These run on the app's database (SQLite, PostgreSQL or MySQL/MariaDB).
Table and column names are checked and quoted, values are bound
parameters, so a rule string can not be used for SQL injection.

Note: `unique` is a friendly early check. Keep a unique **index** in the
migration as well (`.unique()`); two requests at the same moment can both
pass the check, and only the index stops the second one (it answers `409`).

## 7.8 Your own rules

Once at startup (for example in `main.rs` after `db::connect`):

```rust
fornthulani_plugin_validate::extend(
    "even",
    |ctx| ctx.value.as_i64().is_some_and(|n| n % 2 == 0),
    "The :attribute must be even.",
);
```

then use it like any other rule: `"required|integer|even"`.

Inline, for one field:

```rust
use fornthulani_plugin_validate::Rule;

Rules::new().field("code", vec![
    Rule::required(),
    Rule::custom(|v| match v.as_str() {
        Some(s) if s.starts_with("ACME-") => Ok(()),
        _ => Err("The :attribute must start with ACME-.".into()),
    }),
])
```

## 7.9 Who may send this request?

`FormRequest::authorize` runs before validation and answers `403` when it
returns `false`. For real permission checks prefer policies (chapter 11);
they know about the user and the record.

## 7.10 Quick validation without a struct

```rust
let data = req.validate([
    ("q", "required|string|min:2|max:100"),
    ("limit", "nullable|integer|between:1,100"),
])?;
let q = data.str("q").unwrap_or_default();
let limit = data.i64("limit").unwrap_or(20);
```

Next: [Database and models](#8-database-and-models).

---

# 8. Database and models

fornthulani's ORM works like Eloquent: one struct per table, with
`create`, `find`, `update`, `delete`, relations, pagination and a query
builder. Everything is a bound parameter, so SQL injection is not possible
through normal use.

Supported databases:

| Database | Versions | Feature |
|---|---|---|
| SQLite | bundled, nothing to install | `sqlite` |
| PostgreSQL | 12+ | `postgres` (`postgres-tls` for TLS) |
| MySQL / MariaDB | MySQL 8.0+, MariaDB 10.5+ | `mysql` (`mysql-tls` for TLS) |

`fornthulani new app --db <driver>` sets the feature, `src/db.rs`, and
`DATABASE_URL` for you.

## 8.1 Connecting

```sh
# .env
DATABASE_URL=postgres://shop:secret@127.0.0.1:5432/shop
DATABASE_URL=mysql://shop:secret@127.0.0.1:3306/shop
DATABASE_URL=app.db                       # SQLite: a file path
```

`src/db.rs` opens a connection pool at startup (`max_connections`, default
10) and sets a statement timeout (`statement_timeout_ms`, default 5 s), so
a slow query can not block a worker forever.

## 8.2 A model

```sh
$ fornthulani g model Product name price:float stock:integer active:bool
```

```rust
// src/models/product.rs
use fornthulani_plugin_orm::Model;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: Option<i64>,              // None until saved
    pub name: String,
    pub price: f64,
    pub stock: i64,
    pub active: bool,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl Model for Product {
    const TABLE: &'static str = "products";
    const FILLABLE: &'static [&'static str] = &["name", "price", "stock", "active"];
    const HIDDEN: &'static [&'static str] = &[];
    const BOOLS: &'static [&'static str] = &["active"];

    fn id(&self) -> Option<i64> {
        self.id
    }
}
```

It also writes a migration for the table (chapter 9).

### The constants

| Constant | Default | Meaning |
|---|---|---|
| `TABLE` | (required) | table name |
| `FILLABLE` | `[]` | columns `create()` / `update()` may set. **Everything else is ignored.** |
| `HIDDEN` | `[]` | columns never put in JSON output (`password_hash`, `api_token`) |
| `BOOLS` | `[]` | `bool` columns (SQLite and MySQL store 0/1) |
| `CASTS` | `[]` | conversions: `Json`, `DateTime`, `Date`, `Enum`, `Hashed`, `Encrypted`, ... |
| `TIMESTAMPS` | `true` | fill `created_at` / `updated_at` |
| `SOFT_DELETES` | `false` | `delete()` sets `deleted_at` instead of removing the row |
| `PER_PAGE` | `15` | page size for `paginate` |
| `PRIMARY_KEY` | `"id"` | an integer key |

`FILLABLE` is your protection against mass assignment: if a client sends
`"user_id": 1` or `"is_admin": true`, it is not written unless you listed
that column. Set protected columns explicitly in code (see `force_create`
below).

## 8.3 Create, read, update, delete

```rust
use fornthulani_plugin_orm::Model;
use serde_json::json;

// create (only FILLABLE keys are used)
let p = Product::create(&json!({"name": "Mug", "price": 9.5, "stock": 10, "active": true}))?;

// create with protected columns: you decide every value
let order = Order::force_create(&json!({"user_id": user.id, "total": 9.5}))?;

// read
let p = Product::find(1)?;               // Option<Product>
let p = Product::find_or_fail(1)?;       // 404 in a controller when missing
let all = Product::all()?;
let some = Product::find_many(&[3, 1, 2])?;

// update
let mut p = Product::find_or_fail(1)?;
p.update(&json!({"price": 11.0}))?;      // FILLABLE keys only
p.stock -= 1;
p.save()?;                               // writes the struct
p.increment("stock", 5)?;

// delete
p.delete()?;                             // soft when SOFT_DELETES = true
Product::destroy(&[4, 5])?;
```

## 8.4 Queries

```rust
let cheap = Product::query()
    .where_eq("active", true)
    .where_("price", "<", 20)
    .where_like("name", "%mug%")          // case-insensitive
    .order_by_desc("created_at")
    .limit(10)
    .get()?;                              // Vec<Product>

let count = Product::query().where_eq("active", true).count()?;
let names = Product::query().pluck("name")?;                  // Vec<serde_json::Value>
let one = Product::query().where_eq("name", "Mug").first()?;  // Option
```

More: `where_in`, `where_not_in`, `where_null`, `where_between`,
`or_where`, `where_group(|q| ..)`, `where_date`, `where_json`,
`where_full_text`, `when(cond, |q| ..)`, `join`, `group_by`, `sum`, `avg`,
`exists`, `chunk_by_id`, `lazy`. The full list is in the
[ORM README](../fornthulani-plugin-orm/README.md#query-builder).

### Sorting by client input

Never put a client value into `order_by` directly. Use `sort_by` with an
allow-list; the generated `index` controllers already do this:

```rust
// GET /products?sort=-price   ("-" means descending)
Product::query().sort_by(
    req.query_param("sort").as_deref(),
    &["id", "name", "price", "created_at"],   // allowed columns
    ("id", "desc"),                           // default
)
```

A column outside the list answers `400 invalid query parameter`.

### Raw SQL

`where_raw`, `select_raw` and `Db::select` only accept `&'static str`.
You can not pass request data as SQL text by accident; values always go as
bindings:

```rust
Product::query().where_raw("price * stock > ?", vec![1000.into()])
```

## 8.5 Pagination

```rust
let page = Product::query().where_eq("active", true).paginate(page, per_page)?;
Ok(page.json_response())
```

```json
{
  "data": [ { "id": 1, "name": "Mug", "price": 9.5 } ],
  "meta": { "page": 1, "per_page": 15, "total": 42, "last_page": 3 }
}
```

`per_page` is capped at **100**, so `?per_page=1000000` can not dump your
table. `simple_paginate` skips the `COUNT(*)`; `cursor_paginate` is stable
for infinite scroll.

## 8.6 Relations

```rust
use fornthulani_plugin_orm::{Model, Relation};

impl Model for Post {
    const TABLE: &'static str = "posts";
    // ...
    fn relations() -> Vec<Relation> {
        vec![
            Relation::belongs_to::<User>("author", "user_id"),
            Relation::has_many::<Comment>("comments", "post_id"),
            Relation::belongs_to_many::<Tag>("tags", "post_tag", "post_id", "tag_id"),
        ]
    }
}
```

```rust
// eager loading: one query per relation, no N+1
let posts = Post::with(&["author", "comments", "tags"]).paginate(1, 15)?;

// only posts that have comments
let posts = Post::has("comments").get()?;

// count without loading
let posts = Post::query().with_count(&["comments"]).get()?;  // "comments_count"

// many-to-many
post.attach("tags", &[1, 2])?;
post.sync("tags", &[2, 3])?;
```

Loaded relations appear in the JSON output under their name, and `HIDDEN`
columns of related models are removed as well.

Also available: `has_one`, `has_many_through`, `has_one_through`,
`morph_many`, `morph_one`, `morph_to`.

## 8.7 Transactions

```rust
use fornthulani_plugin_orm::Db;

let order = Db::transaction(|_tx| {
    let order = Order::force_create(&json!({"user_id": uid, "total": total}))?;
    for item in &items {
        OrderItem::force_create(&json!({"order_id": order.id, "product_id": item.id}))?;
        Product::query().where_eq("id", item.id).decrement("stock", 1)?;
    }
    Db::after_commit(move || println!("order saved"));   // only after COMMIT
    Ok(order)
})?;
```

`Ok` commits, `Err` (or a panic) rolls everything back. Model calls inside
the closure join the transaction automatically. Nested transactions use
savepoints.

Jobs dispatched inside a transaction are only visible to workers after the
commit (chapter 14).

## 8.8 Soft deletes

```rust
impl Model for Post {
    const SOFT_DELETES: bool = true;      // and t.soft_deletes() in the migration
    // ...
}

post.delete()?;                           // sets deleted_at
Post::all()?;                             // deleted rows are hidden
Post::with_trashed().get()?;              // include them
Post::only_trashed().get()?;
post.restore()?;
post.force_delete()?;                     // really gone
```

## 8.9 Tables without a model

```rust
let rows = Db::table("audit_log").where_eq("user_id", 7).get()?;  // Vec<JSON rows>
```

## 8.10 Encrypted and hashed columns

```rust
const CASTS: &'static [(&'static str, Cast)] = &[
    ("iban", Cast::Encrypted),   // feature "encryption", key in ORM_ENCRYPTION_KEY
    ("pin", Cast::Hashed),       // feature "hashing", argon2id, check with verify_hash
];
```

Next: [Migrations and seeders](#9-migrations-and-seeders).

---

# 9. Migrations and seeders

A migration is a small Rust file that changes the database schema: create a
table, add a column, add an index. Migrations are versioned with your code,
so every developer and every server gets exactly the same schema.

## 9.1 Commands

```sh
cargo run -- migrate                 # run new migrations
cargo run -- migrate --seed          # ... and then the seeders
cargo run -- migrate:status          # what ran, when, in which batch
cargo run -- migrate:rollback        # undo the last batch
cargo run -- migrate:rollback --step=2
cargo run -- migrate:refresh --seed  # rollback all + migrate again
cargo run -- migrate:fresh --seed    # DROP every table + migrate (development!)
cargo run -- migrate:reset           # rollback all
cargo run -- db:seed                 # run all seeders
cargo run -- db:seed --class=DemoUserSeeder
```

In production (`APP_ENV=production`), the commands that delete data
(`migrate:fresh`, `migrate:reset`, `migrate:refresh`, `migrate:rollback`)
are refused unless you add `--force`.

With a release binary: `./shop migrate`, `./shop migrate:status`, and so on.

## 9.2 Creating a table

`fornthulani g model` and `g resource` write the migration for you. For a
change by hand:

```sh
$ fornthulani g migration add_sku_to_products
```

creates `src/migrations/m20261118093000_add_sku_to_products.rs` and
registers it in `src/migrations/mod.rs`. The file starts empty; fill in
`up` and `down`:

```rust
use fornthulani_plugin_orm::{Executor, OrmResult, Schema};

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "products", |t| {
        t.string("sku", 64).nullable().unique();
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "products", |t| {
        t.drop_column("sku");
    })
}
```

A full table:

```rust
pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::create(db, "orders", |t| {
        t.id();                                                     // auto-increment primary key
        t.foreign_id("user_id").constrained("users").cascade_on_delete();
        t.string("status", 20).default("pending");
        t.decimal("total", 10, 2).default(0);
        t.text("note").nullable();
        t.boolean("paid").default(false);
        t.json("meta").nullable();
        t.timestamp("shipped_at").nullable();
        t.timestamps();                                             // created_at, updated_at
        t.soft_deletes();                                           // deleted_at
        t.index(&["user_id", "status"]);
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::drop_if_exists(db, "orders")
}
```

### Column types

`id` `string(name, len)` `text` `integer` `big_integer` `float`
`decimal(name, precision, scale)` `boolean` `date` `timestamp` `json`
`uuid` `binary` `foreign_id`, plus `timestamps()` and `soft_deletes()`.

### Modifiers

`.nullable()` `.default(v)` `.use_current()` `.unique()`
`.constrained("table")` / `.references("col")`
`.cascade_on_delete()` `.null_on_delete()` `.restrict_on_delete()`

### Indexes

`t.index(&["a", "b"])` `t.unique_index(&["email"])` `t.index_named("name", &["col"])`,
and in `Schema::table`: `add_index`, `drop_index`, `rename_column`, `drop_column`.

Money: use `decimal(name, 10, 2)` (or integer cents), never `float`.

## 9.3 Rules that keep you safe

- **Never edit a migration that already ran on a shared database.** Write a
  new one. Changing an old file does nothing on servers where it already
  ran, so the schemas drift apart.
- Always write `down`, so `migrate:rollback` works.
- Migrations run in name order. The generator prefixes a UTC timestamp, so
  you do not need to think about it.
- Each migration runs in its own transaction on SQLite and PostgreSQL. On
  MySQL/MariaDB, DDL commits automatically, so keep each migration small
  (one table or one change per file).
- Run migrations as a separate deploy step (`./shop migrate`), not on app
  startup. Then two servers starting at the same time do not race each other.

## 9.4 Seeders

Seeders fill the database with data: demo users, countries, settings.
They live in `src/seeders.rs`:

```rust
use fornthulani_plugin_orm::{Executor, Model, OrmResult, Seeder};
use serde_json::json;

use crate::models::category::Category;

pub fn all() -> Vec<Box<dyn Seeder>> {
    vec![Box::new(DemoUserSeeder), Box::new(CategorySeeder)]
}

pub struct CategorySeeder;

impl Seeder for CategorySeeder {
    fn run(&self, db: &dyn Executor) -> OrmResult<()> {
        for name in ["Books", "Music", "Games"] {
            // first_or_create: running the seeder twice is safe
            Category::first_or_create(&json!({"name": name}), &json!({}))?;
        }
        let _ = db;
        Ok(())
    }
}
```

```sh
cargo run -- db:seed --class=CategorySeeder
```

The generated `DemoUserSeeder` creates `demo@example.com` /
`hunter2hunter2` for local testing. It **refuses to run in production**:
a known password on a live server is an open door. Do the same in any
seeder that creates logins.

Next: [Authentication](#10-authentication).

---

# 10. Authentication

Authentication answers "who are you?". A project created with `--db`
already has login with **JWT bearer tokens**, the best fit for APIs,
mobile apps and single page apps (Vue, React).

## 10.1 How it works

```
1. POST /login {"email","password"}
       -> password checked with Argon2id
       <- {"token":"eyJ...","token_type":"Bearer","expires_in":900}

2. GET /me
   Authorization: Bearer eyJ...
       -> signature, expiry, issuer and audience checked
       <- {"id":1,"email":"demo@example.com",...}
```

The token is signed with `JWT_SECRET` (HS256). The server stores nothing
per login, so every instance of your service can check tokens without a
shared session store.

## 10.2 Logging in

`src/controllers/auth.rs` (generated):

```rust
pub fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: LoginInput = req.validated()?;
    let hasher = req.provided::<PasswordHasher>()?;
    let user = User::query().where_eq("email", input.email.clone()).first()?;

    // Same work whether the user exists or not: an attacker can not find
    // out which emails are registered by measuring the response time.
    let ok = match &user {
        Some(u) => hasher.verify(&input.password, &u.password_hash),
        None => hasher.verify_dummy(&input.password),
    };
    let user = user
        .filter(|_| ok)
        .ok_or_else(|| ThulaniError::Unauthorized("invalid credentials".into()))?;

    let token = req.jwt()?.issue(&user.id.unwrap_or(0).to_string(), NoClaims {})?;
    Ok(Response::json(Status::OK, &json!({
        "token": token,
        "token_type": "Bearer",
        "expires_in": crate::config::get().auth.token_ttl_secs,
    })))
}
```

`POST /login` is limited to 5 attempts per minute per IP
(`login_rate_per_minute`). A wrong email and a wrong password give the
same answer: `401 {"message":"unauthorized: invalid credentials"}`.

## 10.3 Protecting routes

```rust
use crate::plugins::auth;

router.get("/orders", orders::index).with(auth::required());
```

Without a valid token the controller never runs; the client gets
`401` with a `WWW-Authenticate: Bearer` header.

Inside the controller, get the user:

```rust
let user = crate::plugins::auth::user(req)?;   // User, or 401
```

or, more often, let the policy do it (chapter 11):

```rust
let user = policies::authorize_class::<Order>(req, Ability::Create)?;
```

## 10.4 Registration

The generated app has no sign-up route, because many APIs create users in
another way (an admin panel, invitations, single sign-on). Adding one takes
three small pieces.

`src/requests/register.rs` (add `pub mod register;` to `src/requests/mod.rs`):

```rust
use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterInput {
    pub email: String,
    pub password: String,
}

impl FormRequest for RegisterInput {
    fn rules() -> Rules {
        Rules::new()
            .field("email", "required|email|max:255|unique:users,email")
            .field("password", "required|string|min:12|max:128|confirmed")
    }
}
```

In `src/controllers/auth.rs` (change the ORM import to
`use fornthulani_plugin_orm::{Db, Model};`):

```rust
/// POST /register {"email","password","password_confirmation"}
pub fn register(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: crate::requests::register::RegisterInput = req.validated()?; // 422
    let hash = req.provided::<PasswordHasher>()?.hash(&input.password)?; // Argon2id
    // One transaction: the user and the welcome-email job (queued by
    // UserObserver) are saved together, or not at all.
    let user = Db::transaction(|_| {
        User::create(&json!({ "email": input.email, "password_hash": hash }))
    })?;                                         // the same email at the same moment -> 409
    Ok(user.json_response(Status::CREATED))      // password_hash is HIDDEN
}
```

In `src/routes/auth.rs`:

```rust
router
    .post("/register", auth::register)
    .with(RateLimit::per_minute(5))
    .name("register");
```

Try it:

```sh
$ curl -s localhost:8080/register -H 'Content-Type: application/json' \
    -d '{"email":"ana@example.com","password":"correct horse battery","password_confirmation":"correct horse battery"}'
{"created_at":"...","email":"ana@example.com","id":2,"updated_at":"..."}
```

The `UserObserver` then queues the `SendWelcomeEmail` job (chapters 13, 14).

## 10.5 Passwords

- Argon2id with OWASP parameters (19 MiB memory, 2 iterations). Hashing
  a password on purpose takes some time and memory; that is what makes a
  stolen database expensive to crack.
- At most a few hashes run at the same time, so a flood of login requests
  can not exhaust the server's memory.
- `hasher.needs_rehash(&phc)` tells you when stored hashes use old
  parameters; re-hash on the next successful login.
- Ask for at least 12 characters. Length beats complexity rules.

## 10.6 Token lifetime and logout

Tokens live `token_ttl_secs` (default 900 s = 15 minutes). After that the
client logs in again (or you add a refresh flow). Short tokens limit the
damage if one is stolen.

"Logout" for a stateless token means: the client deletes it. To revoke
tokens on the server before they expire, keep a deny-list of the token's
`jti` claim (for example in a table, checked in a small middleware).

Rotate the signing key without logging everybody out:

```rust
Jwt::new(new_secret.as_bytes())?.previous_key(old_secret.as_bytes())?
```

New tokens use the new key; tokens signed with the old key stay valid
until they expire.

## 10.7 Extra data in the token

```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct AppClaims { pub role: String }

let token = req.jwt()?.issue(&user_id, AppClaims { role: "admin".into() })?;

// route:      .with(JwtAuth::<AppClaims>::new(auth::jwt()))
// controller: let role = &req.claims::<AppClaims>()?.data.role;
```

Keep it small and never put secrets in a token: anyone holding it can
read the payload (it is signed, not encrypted). For permissions, prefer
loading the user and using a policy; then a change takes effect at once,
not when the token expires.

## 10.8 Other methods

The auth plugin has more, for other kinds of clients:

| Method | Use it for | Type |
|---|---|---|
| JWT bearer | SPAs, mobile apps, service-to-service | `Jwt`, `JwtAuth` |
| API keys | machine clients, webhooks, partners | `ApiKeys`, `ApiKeyAuth` (stored as SHA-256, `X-API-Key` header) |
| Cookie sessions + CSRF | a browser app on the same domain | `SessionLayer`, `Csrf` |

```rust
use fornthulani_plugin_auth::prelude::*;

// API keys for an internal service: only the hash is kept in memory
let keys = ApiKeys::new().with_key("billing-service", &cfg.auth.api_key);
router.post("/internal/invoices", internal::invoice).with(ApiKeyAuth::new(keys));
// controller: let caller = req.api_key_id()?;  // "billing-service"
```

See the [auth plugin README](../fornthulani-plugin-auth/README.md) for
sessions, CSRF and running behind a reverse proxy.

Next: [Authorization with policies](#11-authorization-with-policies).

---

# 11. Authorization with policies

Authentication says **who** you are. Authorization says **what you may
do**. fornthulani uses policies and gates, like Laravel, with one important
difference: **everything is denied by default**.

| Situation | Answer |
|---|---|
| no policy registered for the model | 403 |
| the policy does not implement the method | 403 |
| a gate name that was never defined | 403 |
| no valid token | 401 |

So if you forget a rule, the result is "no", never "yes".

## 11.1 Policies come with resources

```sh
$ fornthulani g resource Post title body:text? --owned
```

writes `src/policies/post_policy.rs` and registers it:

```rust
use fornthulani_plugin_policy::{Ability, Decision, Policy};

use crate::models::post::Post;
use crate::models::user::User;

pub struct PostPolicy;

impl Policy<User, Post> for PostPolicy {
    fn before(&self, _user: &User, _ability: Ability) -> Option<Decision> {
        None
    }

    fn view_any(&self, _user: &User) -> Decision {
        Decision::Allow
    }

    fn view(&self, _user: &User, _item: &Post) -> Decision {
        Decision::Allow
    }

    fn create(&self, _user: &User) -> Decision {
        Decision::Allow
    }

    /// Only the owner.
    fn update(&self, user: &User, item: &Post) -> Decision {
        Decision::allow_if(user.id == Some(item.user_id))
    }

    /// Only the owner.
    fn delete(&self, user: &User, item: &Post) -> Decision {
        Decision::allow_if(user.id == Some(item.user_id))
    }

    // restore, force_delete: not written, so denied.
}
```

The three generator modes:

| Command | create | update / delete |
|---|---|---|
| `g resource Post ...` | any signed-in user | any signed-in user (tighten it) |
| `g resource Post ... --owned` | any signed-in user | only the owner (`user_id`) |
| `g policy Post` | denied | denied, until you write the rule |

`--owned` also adds a `user_id` column with a foreign key to `users`, and
the controller sets it **from the token**, never from the request body. A
user can not create a post in someone else's name.

## 11.2 Using the policy in a controller

The generated controllers already call it:

```rust
/// POST /posts
pub fn store(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let user = policies::authorize_class::<Post>(req, Ability::Create)?; // 401 / 403
    // ...
}

/// PATCH /posts/:id
pub fn update(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let mut item = Post::find_or_fail(params.parse("id")?)?;
    policies::authorize(req, Ability::Update, &item)?;                   // 401 / 403
    // ...
}
```

`policies::authorize` loads the signed-in user, runs the policy, and
returns the user, so you do not need a second lookup.

Always load the record **first**, then authorize, then validate and write.
This order makes sure no change happens before the permission check.

## 11.3 Decisions

```rust
Decision::Allow
Decision::deny()                                  // 403 "This action is unauthorized."
Decision::deny_with("Published posts are locked") // 403 with your message
Decision::DenyAsNotFound                          // 404: hide that the record exists
Decision::allow_if(user.id == Some(item.user_id))
```

Use `DenyAsNotFound` for private data (someone else's invoice): the
client can not even find out that invoice 42 exists.

## 11.4 Admins and roles

The generated `users` table has no role column; add one when you need it.

```sh
$ fornthulani g migration add_is_admin_to_users
```

```rust
pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "users", |t| {
        t.boolean("is_admin").default(false);
    })
}
pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "users", |t| {
        t.drop_column("is_admin");
    })
}
```

Add `pub is_admin: bool,` to `User` and `const BOOLS: &'static [&'static str] = &["is_admin"];`.
Do **not** add `is_admin` to `FILLABLE`: then no request can make
itself admin. Set it from a seeder or an admin-only endpoint with
`user.is_admin = true; user.save()?;`.

Then one line in `src/policies/mod.rs` gives admins every ability:

```rust
pub fn register() {
    Gate::before(|user: &User, _ability| user.is_admin.then_some(true));
    Gate::policy(post_policy::PostPolicy);
    // fornthulani:policy-register
}
```

or only for one model, in that policy's `before`:

```rust
fn before(&self, user: &User, _ability: Ability) -> Option<Decision> {
    user.is_admin.then_some(Decision::Allow)
}
```

For several roles, use a string column (`role` with `Cast::Enum(&["user", "editor", "admin"])`)
and compare it in the policy.

## 11.5 Gates: abilities without a model

```rust
// src/policies/mod.rs, in register()
Gate::define("view-reports", |user: &User| user.is_admin);
Gate::define_for("publish", |user: &User, post: &Post| user.id == Some(post.user_id));
```

On a route:

```rust
router
    .get("/reports", reports::index)
    .with(auth::required())
    .with(policies::can("view-reports"));      // 403 before the controller runs
```

In code:

```rust
let user = crate::plugins::auth::user(req)?;
Gate::check(&user, "view-reports")?;            // 403
Gate::check_for(&user, "publish", &post)?;
if Gate::can(&user, "view-reports") { /* ... */ }
```

## 11.6 Private reads

The generated `index` and `show` are public. To make them private:

```rust
// routes: add the token check
router.get("/posts", post::index).with(auth::required());
router.get("/posts/:id", post::show).with(auth::required());

// controller show(): check the policy
let item = Post::find_or_fail(params.parse("id")?)?;
policies::authorize(req, Ability::View, &item)?;

// controller index(): show each user only their own rows
let user = policies::authorize_class::<Post>(req, Ability::ViewAny)?;
let results = Post::query().where_eq("user_id", user.id).paginate(page, per_page)?;
```

Filtering the query is important: a policy checks one record, but a list
must only ever contain rows the user may see.

## 11.7 A new policy by hand

```sh
$ fornthulani g policy Invoice      # needs the model src/models/invoice.rs
```

It starts **strict** (reads allowed, writes denied). Write each rule, and
test it (chapter 17).

Next: [Security](#12-security).

---

# 12. Security

Security is built in, so the easy way is also the safe way. This chapter
explains what the framework does for you, what you still have to do, and
gives a checklist for going live.

## 12.1 What you get without doing anything

### HTTP

- A strict HTTP/1.1 parser: no header folding, one `Host`, one numeric
  `Content-Length`, `Transfer-Encoding` refused. This closes the usual
  request smuggling tricks.
- Limits on the request line (414), headers (431), body (413, checked
  **before** reading it), and deadlines for headers and body, so slow
  clients (slowloris) can not hold connections open.
- A connection limit: extra connections get a fast `503` instead of
  bringing the server down.
- Clean paths: `..`, encoded slashes and control characters are refused
  before routing.
- A panic in your controller becomes a `500`; the server keeps running.
- Security headers on every response: `X-Content-Type-Options: nosniff`,
  `Referrer-Policy`, `X-Frame-Options`, `Cross-Origin-Resource-Policy`,
  `Cache-Control: no-store` and a locked-down `Content-Security-Policy`
  (API mode), plus `X-Request-Id`.
- Errors: a 500 never shows internal details. Only "Internal Server Error"
  goes to the client; the cause goes to the log with the request id.

### Data

- Every value is a bound parameter. Raw SQL fragments must be
  `&'static str` literals, so request data can not become SQL text.
- `FILLABLE` is empty by default: nothing is mass-assigned unless you
  list it. `validated()` drops undeclared fields too.
- `HIDDEN` columns (`password_hash`) never appear in JSON.
- `per_page` is capped at 100 and `sort` must be in an allow-list.
- An `UPDATE` or `DELETE` without `WHERE` is refused.
- MySQL sessions run in strict mode (`NO_BACKSLASH_ESCAPES`, `#` comments
  refused, local file loading disabled).

### Auth

- Argon2id password hashing with a limit on parallel hashes (no memory
  exhaustion), and the same timing for unknown emails.
- JWT: algorithm pinned to HS256 (`none` and others refused), expiry
  required, issuer and audience checked, 32-byte minimum secret.
- Login rate limit (5 per minute per IP) and a global rate limit
  (300 per minute per IP), with `Retry-After` headers.
- Policies deny by default.

### Generated projects

- Random secrets per project in `.env` (mode `0600`, gitignored).
- Startup fails with a weak `JWT_SECRET`.
- CORS is closed until you list origins.
- Destructive database commands and demo seeders are refused in production.

## 12.2 What you have to do

The framework can not know your business rules. These are on you:

1. **Authorize every write.** Use `policies::authorize` in every
   controller that changes data (the generator does it for you).
2. **Filter lists by user** where data is private (chapter 11.6).
3. **Set owner fields from the token**, never from the body
   (`--owned` does this).
4. **Validate every input** with `req.validated()`.
5. **Do not put secrets into 4xx messages, logs or tokens.**
6. **Keep `HIDDEN` up to date** when you add sensitive columns
   (`api_token`, `reset_code`, `iban`).
7. **Write tests for your policies** (chapter 17).

## 12.3 Common attacks and the answer

| Attack | Protection |
|---|---|
| SQL injection | bound parameters, `&'static str` raw SQL, `sort_by` allow-list |
| Mass assignment (`"is_admin": true`) | `FILLABLE` + `validated()` only returns declared fields |
| IDOR (`GET /invoices/43` of another user) | policies, `DenyAsNotFound`, filtered lists |
| Brute force login | rate limit, Argon2id, short tokens |
| User enumeration | same answer and timing for unknown emails |
| Token forgery | HS256 pinned, 32-byte secret, `exp`/`iss`/`aud` checks |
| Request smuggling | strict parser, `Transfer-Encoding` refused |
| Slowloris / big bodies | deadlines, size limits checked before reading |
| Path traversal | clean paths, `FileStream::open_within` |
| ReDoS | linear-time regex engine in validation |
| XSS via the API | JSON only, `nosniff`, strict CSP; escape output in the frontend |
| CSRF | bearer tokens are not sent automatically by browsers; for cookie sessions use `Csrf` |
| Leaking stack traces | 500 body is always generic |

## 12.4 Secrets

- Keep them in `.env` locally and in your platform's secret store in
  production (Docker secrets, Kubernetes secrets, a vault).
- Use different secrets for development, staging and production.
- Rotate `JWT_SECRET` with `Jwt::previous_key` (chapter 10.6) so users stay
  logged in during the switch.
- If a secret was committed by mistake: rotate it. Removing it from git
  history is not enough.

## 12.5 Going live checklist

- [ ] `APP_ENV=production`
- [ ] new `JWT_SECRET`, `CSRF_SECRET`, `API_KEY` (`openssl rand -base64 32`)
- [ ] database user with only the rights the app needs (no `SUPER`, no `CREATE DATABASE`)
- [ ] database TLS: `sslmode=require` (PostgreSQL, feature `postgres-tls`) or
      `ssl-mode=VERIFY_IDENTITY` (MySQL/MariaDB, feature `mysql-tls`)
- [ ] HTTPS in front (nginx, Caddy, a cloud load balancer); the app listens
      on a private interface
- [ ] trusted proxy set for the rate limiter (`ClientIp::trust_proxy`), or
      every client looks like the proxy
- [ ] `[cors] allowed_origins` lists only your frontend
- [ ] backups of the database, and a restore you have tried
- [ ] `cargo audit` in your CI (`cargo install cargo-audit`; the framework CI runs it too)
- [ ] logs are collected and the log files are not public

Report a vulnerability in the framework privately; see
[SECURITY.md](../SECURITY.md).

Next: [Observers and model events](#13-observers-and-model-events).

---

# 13. Observers and model events

An observer is code that runs automatically when a model is created,
updated or deleted: "on create, send a welcome email", "on update, write
an audit log", "on delete, remove the files". Your controllers stay short,
and the rule applies everywhere the model is saved: API, jobs, seeders.

## 13.1 Create an observer

```sh
$ fornthulani g observer Order
added observer OrderObserver (src/observers/order_observer.rs)
```

The generator writes the file and registers it in `src/observers/mod.rs`:

```rust
pub fn register() {
    crate::models::user::User::observe(user_observer::UserObserver);
    crate::models::order::Order::observe(order_observer::OrderObserver);
    // fornthulani:observer-register
}
```

`observers::register()` is called in `main.rs` at startup, for the server
**and** for the queue worker.

## 13.2 The events

| fornthulani | Laravel | When | Can change data | Can cancel |
|---|---|---|---|---|
| `saving` | `saving` | before INSERT or UPDATE | yes (`attrs`) | yes |
| `creating` | `creating` | before INSERT | yes (`attrs`) | yes |
| `created` | `created` | after INSERT ("on create") | no | yes, with a transaction |
| `updating` | `updating` | before UPDATE | yes (`changes`) | yes |
| `updated` | `updated` | after UPDATE ("on update") | no | yes, with a transaction |
| `saved` | `saved` | after INSERT or UPDATE | no | yes, with a transaction |
| `deleting` | `deleting` | before DELETE | no | yes |
| `deleted` | `deleted` | after DELETE ("on delete") | no | yes, with a transaction |
| `restoring` | `restoring` | before a soft-delete restore | no | yes |
| `restored` | `restored` | after a restore | no | yes, with a transaction |

Order:

```
create:  saving -> creating -> INSERT -> created -> saved
update:  saving -> updating -> UPDATE -> updated -> saved
delete:  deleting -> DELETE -> deleted
restore: restoring -> UPDATE -> restored
```

Returning `Err(..)` from a "before" hook (`saving`, `creating`,
`updating`, `deleting`) stops the write: nothing reaches the database. An
`Err` from an "after" hook (`created`, ...) is returned to the caller; wrap
the write in `Db::transaction` when that must undo the INSERT as well.

## 13.3 Examples

### Set a value before saving (a slug)

```rust
use fornthulani_plugin_orm::{Executor, ModelObserver, OrmResult};
use serde_json::{Map, Value};

use crate::models::post::Post;

pub struct PostObserver;

impl ModelObserver<Post> for PostObserver {
    fn creating(&self, attrs: &mut Map<String, Value>, _ex: &dyn Executor) -> OrmResult<()> {
        if let Some(title) = attrs.get("title").and_then(Value::as_str) {
            let slug: String = title
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            attrs.insert("slug".into(), Value::String(slug));
        }
        Ok(())
    }
}
```

(Add `slug` to the struct and the migration. Values set in a hook are
written even if `slug` is not in `FILLABLE`: the hook is your code, not
client input.)

### Stop a change

```rust
use fornthulani_plugin_orm::OrmError;

fn deleting(&self, order: &Order, _ex: &dyn Executor) -> OrmResult<()> {
    if order.paid {
        return Err(OrmError::Rejected("paid orders can not be deleted".into()));
    }
    Ok(())
}
```

`OrmError::Rejected` answers `422 {"message":"unprocessable: paid orders can not be deleted"}`.
Your message is shown to the client, so write it for humans. Other ORM
errors keep their details in the log.

Rules that depend on **who** is asking belong in a policy (chapter 11).
Rules that are always true for the data ("a paid order is never
deleted") belong in an observer.

### Queue a job "on create"

The generated `UserObserver` does this:

```rust
impl ModelObserver<User> for UserObserver {
    fn created(&self, user: &User, ex: &dyn Executor) -> OrmResult<()> {
        if let Some(id) = user.id {
            SendWelcomeEmail { user_id: id }.dispatch_on(ex)?;
        }
        Ok(())
    }
}
```

`dispatch_on(ex)` puts the job on the same connection as the INSERT. Inside
`Db::transaction`, the user and the job are committed together, or both
rolled back. A worker never sees a job for a user that does not exist.

Do slow work (email, HTTP calls, images) in a **job**, not in the
observer. The observer runs inside the request, and the client waits.

### Audit log "on update"

```rust
fn updating(&self, order: &Order, changes: &mut Map<String, Value>, ex: &dyn Executor) -> OrmResult<()> {
    let changed: Vec<&str> = changes.keys().map(String::as_str).collect();
    fornthulani_plugin_orm::Query::new("audit_log").insert_on(ex, vec![
        ("model".into(), "order".into()),
        ("model_id".into(), order.id.unwrap_or(0).into()),
        ("columns".into(), changed.join(",").into()),
    ])?;
    Ok(())
}
```

## 13.4 Hooks on the model itself

For a rule that belongs to the model, you can also implement the same
methods directly in `impl Model for Order` (`fn creating(attrs, ex)`,
`fn created(&self, ex)`, ...). Model hooks run before observers.

## 13.5 Turning events off

```rust
// e.g. a bulk import that should not send 10,000 welcome emails
User::without_events(|| User::create(&row))?;
```

Bulk operations (`insert_many`, `upsert`, query `update()` / `delete()`)
never fire events, the same as in Laravel. Use them for speed, and
remember that observers do not see those changes.

Next: [Jobs, queues and scheduling](#14-jobs-queues-and-scheduling).

---

# 14. Jobs, queues and scheduling

A job is work that should not make the client wait: sending an email,
resizing an image, calling a slow API, building a report. The controller
**dispatches** the job (a row in the `jobs` table) and answers right away;
a **worker** process picks it up and runs it.

fornthulani stores jobs in your normal database (SQLite, PostgreSQL or
MySQL/MariaDB). There is no Redis or message broker to install.

```
 API process                        database              worker process
 ─────────────                      ────────              ──────────────
 SendInvoice{..}.dispatch()  ──>  jobs (pending)  ──>  queue:work runs run()
 answer 202 right away                                  retry on error, log, done
```

## 14.1 Your first job

```sh
$ fornthulani g job SendInvoice
added job SendInvoice (src/jobs/send_invoice.rs)
```

```rust
// src/jobs/send_invoice.rs
use fornthulani_plugin_jobs::{Job, JobContext, JobError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct SendInvoice {
    pub order_id: i64,
}

impl Job for SendInvoice {
    /// Stored with every queued job: never rename it while jobs are queued.
    const NAME: &'static str = "send_invoice";

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        let order = Order::find_or_fail(self.order_id)?;       // DB error -> retried
        mailer::send_invoice(&order).map_err(JobError::retry)?; // temporary -> retried
        if order.cancelled {
            return Err(JobError::permanent("order was cancelled")); // give up now
        }
        fornthulani_plugin_log::info!("invoice sent (job {}, attempt {})", ctx.job_id, ctx.attempt);
        Ok(())
    }
}
```

The generator also registers it in `src/jobs/mod.rs`:

```rust
pub fn boot(cfg: &crate::config::Config) {
    jobs::configure(cfg.jobs.clone());
    jobs::register::<send_welcome_email::SendWelcomeEmail>();
    jobs::register::<send_invoice::SendInvoice>();
    // fornthulani:job-register
}
```

Keep the payload small: ids, not whole models. **Never put passwords,
tokens or card numbers in a job**: the payload is stored as plain JSON.

## 14.2 Dispatching

```rust
use fornthulani_plugin_jobs::Job;   // brings .dispatch() and .pending()

SendInvoice { order_id: 7 }.dispatch()?;                              // as soon as possible
SendInvoice { order_id: 7 }.pending().delay(300).dispatch()?;         // in 5 minutes
SendInvoice { order_id: 7 }.pending().at(unix_timestamp).dispatch()?; // at a time
SendInvoice { order_id: 7 }.pending().on_queue("mail").priority(1).dispatch()?;
SendInvoice { order_id: 7 }.pending().max_attempts(10).timeout(120).dispatch()?;
```

In a controller, answer `202 Accepted` when the work happens later:

```rust
pub fn send(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let order = Order::find_or_fail(params.parse("id")?)?;
    policies::authorize(req, Ability::Update, &order)?;
    let job_id = SendInvoice { order_id: order.id.unwrap_or(0) }.dispatch()?;
    Ok(Response::json(Status::ACCEPTED, &serde_json::json!({ "job_id": job_id })))
}
```

### Together with your data: `dispatch_on`

```rust
Db::transaction(|tx| {
    let order = Order::force_create(&attrs)?;
    SendInvoice { order_id: order.id.unwrap_or(0) }.dispatch_on(tx)?;
    Ok(order)
})?;
```

The job is saved in the same transaction. Workers see it only after the
commit, and if anything fails it disappears with the order. This is the
safe default when a job belongs to a database change. Observers get the
connection as `ex` for exactly this reason (chapter 13).

## 14.3 The worker

```sh
cargo run -- queue:work                       # every queue, forever (Ctrl-C to stop)
cargo run -- queue:work --once                # one round, then exit (handy in tests)
cargo run -- queue:work --queues mail         # only the mail queue
cargo run -- queue:work --queues 'critical,*' # critical first, then every other queue
cargo run -- queue:work --concurrency 8       # 8 jobs in parallel
```

Without `--queues`, the worker serves every queue that is not paused. With
a list, earlier queues go first; later ones run when the earlier ones are
empty.

The worker is the same binary as the API. In production you run it as a
second process (chapter 18). Run as many workers as you like, on as many
machines as you like: each job is claimed by exactly one of them.

## 14.4 Errors and retries

| What happens in `run` | Result |
|---|---|
| `Ok(())` | succeeded |
| `Err(JobError::retry(e))` or `?` on an ORM error | tried again later, up to `MAX_ATTEMPTS` |
| `Err(JobError::permanent("why"))` | failed now, no more tries |
| a panic | caught; counts as a retryable failure, stack trace stored |
| longer than `TIMEOUT_SECS` | the worker stops waiting, retries; `ctx.is_cancelled()` turns true |

Default waits between tries: 30 s, 2 min, 10 min. Change it per job:

```rust
use fornthulani_plugin_jobs::Backoff;

impl Job for SendInvoice {
    const NAME: &'static str = "send_invoice";
    const QUEUE: &'static str = "mail";
    const MAX_ATTEMPTS: u32 = 5;
    const TIMEOUT_SECS: u64 = 30;

    fn backoff() -> Backoff {
        Backoff::exponential(10).max(3600).jitter(true)
    }

    fn on_failure(&self, error: &JobError, ctx: &JobContext<'_>) {
        fornthulani_plugin_log::error!("invoice job {} failed for good: {error}", ctx.job_id);
    }

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> { /* ... */ Ok(()) }
}
```

**Jobs can run twice** (for example when a worker machine dies in the
middle). Write them so that a second run does no harm: check
`if order.invoice_sent_at.is_some() { return Ok(()); }` first.

## 14.5 Failed jobs

```sh
cargo run -- queue:status          # pending / running / failed per queue
cargo run -- queue:failed          # failed jobs with their error
cargo run -- queue:retry 42        # try job 42 once more
cargo run -- queue:retry all
cargo run -- queue:forget 42       # delete it
cargo run -- queue:flush           # remove old finished jobs
cargo run -- queue:pause mail      # stop taking jobs from a queue
cargo run -- queue:resume mail
cargo run -- queue:monitor         # live view
```

## 14.6 Unique jobs

Only one pending "rebuild the search index for shop 3":

```rust
let shop_id = 3;
RebuildIndex { shop_id }.pending().unique(&format!("index:{shop_id}")).dispatch()?;
```

A second dispatch while the first is still pending returns the same job
id instead of queuing a duplicate. `unique_for(60)` means "at most one per
60 seconds".

## 14.7 Batches and chains

```rust
use fornthulani_plugin_jobs::{Batch, Chain};

// many jobs at once, with progress
let batch_id = Batch::new()
    .add_job(ResizeImage { id: 1 })
    .add_job(ResizeImage { id: 2 })
    .dispatch()?;
let info = Batch::find(batch_id)?;   // Option<BatchInfo>: total, pending, failed, status()

// one after another: the next starts only when the previous succeeded
Chain::new()
    .then(ChargeCard { order_id })
    .then(SendReceipt { order_id })
    .then_pending(AskForReview { order_id }.pending().delay(86_400)) // a day later
    .dispatch()?;
```

If a job in a chain fails for good, the rest does not run. `queue:retry`
on the failed job continues the chain from there.

## 14.8 Jobs that write a lot: `TRANSACTION`

```rust
impl Job for CloseMonth {
    const NAME: &'static str = "close_month";
    const TRANSACTION: bool = true;   // commit on Ok, roll back on any error or panic

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        let db = ctx.db();            // the open transaction
        Invoice::create_on(db, &serde_json::json!({ "month": self.month }))?;
        Ok(())
    }
}
```

## 14.9 Scheduling (cron)

Recurring tasks are listed in `src/jobs/mod.rs`:

```rust
pub fn schedule() -> Schedule {
    Schedule::new()
        .job("cleanup", "every 10 minutes", || Cleanup {})
        .job("digest", "0 8 * * 1-5", || SendDigest {})          // 08:00 UTC, Monday to Friday
        .job("backup", "daily", || Backup {}).only_in(&["production"])
}
```

Expressions:

| Expression | Means |
|---|---|
| `every minute`, `every 5 minutes` | |
| `hourly`, `every 6 hours` | at minute 0 |
| `daily`, `every 2 days` | at 00:00 UTC |
| `0 3 * * *` | cron: minute hour day month weekday, **UTC** |
| `*/15 9-17 * * 1-5` | every 15 min, 09:00 to 17:59, Monday to Friday |

There is no "daily at 13:00" form; use cron (`0 13 * * *`).

The scheduler does not run by itself. Call it **every minute** from cron
or a systemd timer:

```cron
* * * * * cd /srv/shop && ./shop schedule:run >> storage/logs/schedule.log 2>&1
```

`schedule:run` only queues the jobs that are due; a worker runs them. It
is safe to call on several machines: each task fires once per minute.

```sh
cargo run -- schedule:list   # what runs when
```

Turn tasks off without a deploy: `JOBS_SCHEDULE_ENABLED=false` or
`JOBS_SCHEDULE_DISABLED=backup,digest`.

## 14.10 Configuration

```toml
[jobs]
default_queue = "default"
poll_interval_ms = 500      # how often an idle worker looks for work
max_concurrency = 4         # jobs in parallel per worker
default_max_attempts = 3
default_timeout_secs = 60
schedule_enabled = true
```

Each key can be overridden with `JOBS_<KEY>`, for example
`JOBS_MAX_CONCURRENCY=16`.

## 14.11 When to use a real broker

A database queue is perfect for emails, images, exports and webhooks, up
to hundreds of jobs per second. If you need thousands per second, or jobs
shared between services written in other languages, use a broker such as
RabbitMQ, SQS or Redis. The rest of your app stays the same.

Next: [Logging](#15-logging).

---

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

Next: [Using it with Vue.js (or any frontend)](#16-using-it-with-vuejs-or-any-frontend).

---

# 16. Using it with Vue.js (or any frontend)

fornthulani only speaks JSON, so any frontend works: Vue, React, Svelte,
Angular, a mobile app, or another server. This chapter uses **Vue 3 +
Vite + Pinia + axios**, but the ideas are the same everywhere.

```
 browser (Vue, port 5173)  --- JSON + Bearer token --->  fornthulani API (port 8080)
```

## 16.1 Allow the frontend origin (CORS)

Browsers block calls to another origin unless the API allows it. Open
`fornthulani.toml`:

```toml
[cors]
allowed_origins = ["http://localhost:5173"]          # Vite dev server
```

In production, list the real address(es) only:

```bash
CORS_ALLOWED_ORIGINS=https://app.example.com,https://admin.example.com
```

What the CORS plugin does for you:

- answers the browser's `OPTIONS` preflight;
- allows the `Content-Type` and `Authorization` request headers;
- exposes `X-Request-Id` and `Content-Disposition` to JavaScript;
- never allows credentials together with `"*"`.

An empty list means CORS is off, which is right for APIs that are only
called by servers or mobile apps.

Tip: in development you can also skip CORS completely with a Vite proxy:

```js
// vite.config.js
export default {
  server: { proxy: { '/api': { target: 'http://localhost:8080', rewrite: p => p.replace(/^\/api/, '') } } },
}
```

## 16.2 Create the Vue project

```bash
npm create vue@latest shop-web      # choose: Pinia = yes, Router = yes
cd shop-web
npm install axios
echo "VITE_API_URL=http://localhost:8080" > .env.development
npm run dev
```

## 16.3 One axios instance for the whole app

`src/api.js`:

```js
import axios from 'axios'
import { useAuth } from './stores/auth'
import router from './router'

const api = axios.create({
  baseURL: import.meta.env.VITE_API_URL,
  headers: { Accept: 'application/json' },
})

// Send the token on every request.
api.interceptors.request.use((config) => {
  const auth = useAuth()
  if (auth.token) config.headers.Authorization = `Bearer ${auth.token}`
  return config
})

// Expired or invalid token -> back to the login page.
api.interceptors.response.use(
  (r) => r,
  (error) => {
    if (error.response?.status === 401) {
      useAuth().logout()
      router.push({ name: 'login' })
    }
    return Promise.reject(error)
  },
)

export default api
```

Bearer tokens are sent in a header, not in cookies, so you do **not**
need `withCredentials`, and CSRF attacks do not apply.

## 16.4 Login store (Pinia)

`src/stores/auth.js`:

```js
import { defineStore } from 'pinia'
import api from '../api'

export const useAuth = defineStore('auth', {
  state: () => ({
    token: sessionStorage.getItem('token'),
    user: null,
  }),
  getters: { loggedIn: (s) => !!s.token },
  actions: {
    async login(email, password) {
      const { data } = await api.post('/login', { email, password })
      // data = { token, token_type: "Bearer", expires_in: 900 }
      this.token = data.token
      sessionStorage.setItem('token', data.token)
      await this.fetchMe()
    },
    async fetchMe() {
      const { data } = await api.get('/me')
      this.user = data
    },
    logout() {
      this.token = null
      this.user = null
      sessionStorage.removeItem('token')
    },
  },
})
```

Notes:

- Tokens live `token_ttl_secs` seconds (default 900 = 15 minutes; set in
  `[auth]`). When it ends, the API answers `401` and the interceptor
  sends the user to the login page.
- `sessionStorage` is cleared when the tab closes. It is still readable
  by JavaScript, so keep your frontend free of XSS: never use `v-html`
  with user data.
- `/login` is rate limited. Show the `429` message (it starts with "too many
  requests") if it happens.

## 16.5 Showing validation errors

When validation fails, the API answers `422`:

```json
{ "message": "The email field must be a valid email address.",
  "errors": { "email": ["The email field must be a valid email address."] } }
```

A small helper and a form:

```vue
<script setup>
import { ref } from 'vue'
import api from '../api'

const form = ref({ total: '', note: '' })
const errors = ref({})
const message = ref('')

async function save() {
  errors.value = {}
  message.value = ''
  try {
    await api.post('/orders', form.value)
    message.value = 'Saved'
  } catch (e) {
    if (e.response?.status === 422) errors.value = e.response.data.errors ?? {}
    else message.value = e.response?.data?.message ?? 'Network error'
  }
}
</script>

<template>
  <form @submit.prevent="save">
    <input v-model="form.total" placeholder="Total" />
    <small v-if="errors.total">{{ errors.total[0] }}</small>

    <input v-model="form.note" placeholder="Note" />
    <small v-if="errors.note">{{ errors.note[0] }}</small>

    <button>Save</button>
    <p>{{ message }}</p>
  </form>
</template>
```

Every other error has the same simple shape, `{"message": "..."}`, so
`e.response.data.message` is always safe to show.

| Status | Meaning for the UI |
|---|---|
| 401 | not logged in or token expired: go to login |
| 403 | logged in, but not allowed (policy): show "not allowed" |
| 404 | not found |
| 409 | conflict, e.g. email already taken |
| 422 | show `errors.<field>[0]` under each input |
| 429 | too many requests: wait and retry |
| 500 | show "something went wrong" and the `X-Request-Id` header |

## 16.6 Lists and pagination

`GET /orders?page=2&per_page=20` returns:

```json
{ "data": [ { "id": 21, "total": 9.5, "note": null, "paid": false } ],
  "meta": { "total": 57, "page": 2, "per_page": 20, "last_page": 3 } }
```

```vue
<script setup>
import { ref, watch } from 'vue'
import api from '../api'

const page = ref(1)
const orders = ref([])
const meta = ref({})

async function load() {
  const { data } = await api.get('/orders', { params: { page: page.value, per_page: 20 } })
  orders.value = data.data
  meta.value = data.meta
}
watch(page, load, { immediate: true })
</script>

<template>
  <ul><li v-for="o in orders" :key="o.id">#{{ o.id }} {{ o.total }}</li></ul>
  <button :disabled="page <= 1" @click="page--">Previous</button>
  {{ meta.page }} / {{ meta.last_page }}
  <button :disabled="page >= meta.last_page" @click="page++">Next</button>
</template>
```

## 16.7 Protect pages in the router

```js
// src/router/index.js
router.beforeEach((to) => {
  const auth = useAuth()
  if (to.meta.requiresAuth && !auth.loggedIn) return { name: 'login' }
})
```

Hiding a page is only for comfort. The real protection is on the API:
`auth::required()` and policies (chapter 11) check every request.

## 16.8 Deploying API and frontend together

Two common setups:

1. **Same domain** (simplest, no CORS): a reverse proxy serves the Vue
   build at `https://example.com/` and forwards `https://example.com/api/`
   to fornthulani. See chapter 18.
2. **Two domains**: `https://app.example.com` (static files on any CDN)
   and `https://api.example.com` (fornthulani), with
   `CORS_ALLOWED_ORIGINS=https://app.example.com`.

Next: [Testing](#17-testing).

---

# 17. Testing

Rust's own test runner is all you need: `cargo test`. No extra tool, no
special framework. This chapter shows four levels, from fastest to most
complete.

| Level | What | Speed |
|---|---|---|
| 1. unit tests | services, plain functions | instant |
| 2. policy tests | who may do what | instant |
| 3. HTTP tests | a real server in the test | fast |
| 4. `curl.sh` | the running app, end to end | a few seconds |

## 17.1 Unit tests for services

Keep business rules in `src/services/` as plain functions. They are easy
to test because they do not need HTTP or a database.

```rust
// src/services/pricing.rs
pub fn total_with_vat(net: f64, vat_percent: f64) -> f64 {
    ((net * (100.0 + vat_percent)).round()) / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_vat() {
        assert_eq!(total_with_vat(100.0, 20.0), 120.0);
    }
}
```

```bash
cargo test                  # all tests
cargo test pricing          # only tests whose name contains "pricing"
```

## 17.2 Policy tests

Policies are plain structs, so you can test them without a server or a
database. Write down your security rules as tests: if someone changes a
rule by mistake, the test fails.

```rust
// at the end of src/policies/order_policy.rs
#[cfg(test)]
mod tests {
    use super::*;
    use fornthulani_plugin_policy::Decision;

    fn user(id: i64) -> User {
        User { id: Some(id), email: format!("u{id}@example.com"), password_hash: String::new(),
               created_at: None, updated_at: None }
    }
    fn order(owner: i64) -> Order {
        Order { id: Some(1), user_id: owner, total: 10.0, note: None, paid: false,
                category_id: 1, created_at: None, updated_at: None }
    }

    #[test]
    fn only_the_owner_can_update() {
        assert_eq!(OrderPolicy.update(&user(1), &order(1)), Decision::Allow);
        assert_ne!(OrderPolicy.update(&user(2), &order(1)), Decision::Allow);
    }
}
```

(The fields of `User` and `Order` are the ones in your `src/models/`.)

## 17.3 Use a separate test database

Tests that touch the database should never use your development data.
Environment variables win over `.env` (chapter 4), so:

```bash
DATABASE_URL=storage/test.sqlite cargo run -- migrate:fresh --seed
DATABASE_URL=storage/test.sqlite cargo test -- --test-threads=1
```

For MySQL/MariaDB or PostgreSQL, create a database such as `shop_test`
and point `DATABASE_URL` at it the same way. `--test-threads=1` makes
tests that share one database run one after another.

## 17.4 HTTP tests with a real server

`Server::spawn` starts the server in a background thread, so a test can
send real HTTP requests. Put this in `src/http_tests.rs` and add
`#[cfg(test)] mod http_tests;` to `src/main.rs`:

```rust
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

/// Start the app on a free port, the same way main.rs does.
fn start() -> String {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let addr = format!("127.0.0.1:{port}");
    let cfg = crate::config::get();
    crate::db::connect(cfg).unwrap();
    let jwt = crate::plugins::auth::jwt();
    let server = fornthulani::Server::with_config(
        crate::app::build_router(jwt.clone()),
        fornthulani::ServerConfig::development().api_only(true),
    )
    .with_app_config(cfg.clone());
    let server = crate::plugins::register(server, jwt);
    let (_handle, _join) = server.spawn(&addr).unwrap();
    addr
}

/// A tiny HTTP GET: returns (status, body).
fn get(addr: &str, path: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let code = out[9..12].parse().unwrap();
    let body = out.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (code, body)
}

#[test]
fn hello_works_and_me_needs_a_token() {
    let addr = start();
    assert_eq!(get(&addr, "/hello").0, 200);

    let (code, body) = get(&addr, "/me");
    assert_eq!(code, 401);
    assert!(body.contains("message"));
}
```

If you prefer a nicer HTTP client, add one as a dev-dependency (for
example `ureq`) and use it instead of the `get` helper.

## 17.5 Testing jobs

Jobs are structs with a `run` method, so the logic can be tested
directly. To test the full path (dispatch, queue, worker), dispatch the
job and then run the worker once:

```bash
cargo run -- queue:work --once      # run one job and exit
cargo run -- queue:status           # how many are pending, running, failed
cargo run -- queue:failed           # failed jobs and their errors
```

## 17.6 End to end with `curl.sh`

Every generated project has `curl.sh`. Start the app, then run it. It
logs in, calls the routes and checks the status codes, including the
security ones (401 without a token or with bad credentials, 415 for a
wrong content type).

```bash
cargo run -- migrate --seed
cargo run &                      # or in a second terminal
./curl.sh
BASE=http://127.0.0.1:9000 ./curl.sh     # another address
```

Add a few lines for every new route, for example a 422 check:

```bash
S=$(status -X POST "$BASE/orders" -H "authorization: Bearer $TOKEN" \
  -H 'content-type: application/json' -d '{}')
[[ "$S" == "422" ]] && ok "POST /orders (empty) -> 422" || no "POST /orders empty ($S)"
```

Add a check like this for every new route. It is the quickest way to know that
the API still works after a change.

## 17.7 In CI

A simple GitHub Actions job:

```yaml
- run: cargo fmt --all -- --check
- run: cargo clippy --all-targets -- -D warnings
- run: DATABASE_URL=storage/test.sqlite cargo run -- migrate:fresh --seed
- run: DATABASE_URL=storage/test.sqlite cargo test -- --test-threads=1
- run: cargo audit                # known security issues in dependencies
```

Next: [Deployment](#18-deployment).

---

# 18. Deployment

A fornthulani app compiles to **one small binary**. There is no PHP-FPM,
no runtime to install and no `vendor/` folder to upload. This chapter
shows a production checklist, a Dockerfile, a `docker-compose.yml` with
API, worker, scheduler and database, and a plain Linux server setup.

The examples use a project called `shop`. Replace it with your crate
name (the `name` in `Cargo.toml`).

## 18.1 Production checklist

| Do | Why |
|---|---|
| `APP_ENV=production` | strict secret checks at startup; destructive commands need `--force` |
| strong `JWT_SECRET` (`openssl rand -base64 32`) | startup refuses short secrets |
| real `DATABASE_URL`, not the example password | startup refuses the example password in production |
| `HOST=0.0.0.0` inside containers | otherwise the API only listens inside the container |
| `CORS_ALLOWED_ORIGINS` = your frontend only | never `*` for a private API |
| HTTPS in front (Caddy, Nginx, Traefik, a cloud load balancer), with HSTS | tokens must never travel in clear text |
| run `migrate` as its own step | never migrate automatically on every start |
| one `queue:work` per worker container | jobs survive restarts; add more workers when needed |
| exactly one scheduler | otherwise scheduled tasks run twice |
| `cargo audit` in CI | known security issues in dependencies |
| back up the database | and try a restore once |

## 18.2 Build a release binary

```bash
cargo build --release
ls -lh target/release/shop
```

Copy the binary, `fornthulani.toml` and a `storage/` folder to the
server. Secrets go into environment variables, not into files you commit.

## 18.3 Dockerfile

Put this `Dockerfile` in the project root:

```dockerfile
# ---- build ----
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked

# ---- run ----
FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /app app
WORKDIR /app
COPY --from=build /src/target/release/shop /app/shop
COPY fornthulani.toml /app/fornthulani.toml
RUN mkdir -p /app/storage/logs && chown -R app:app /app/storage
USER app

ENV APP_ENV=production HOST=0.0.0.0 PORT=8080
EXPOSE 8080
CMD ["/app/shop", "serve"]
```

And a `.dockerignore`, so secrets and build files stay out of the image:

```
target
.env
*.db
storage/logs
.git
```

Security notes: the container runs as a normal user (not root), and the
final image has no compiler and no source code.

## 18.4 docker-compose: API, worker, scheduler, database

`docker-compose.yml` (MariaDB here; PostgreSQL works the same way):

```yaml
x-app: &app
  build: .
  image: shop:latest
  environment:
    APP_ENV: production
    DATABASE_DRIVER: mysql
    DATABASE_URL: mysql://shop:${DB_PASSWORD}@db:3306/shop
    JWT_SECRET: ${JWT_SECRET}
    CORS_ALLOWED_ORIGINS: https://app.example.com
  depends_on:
    db:
      condition: service_healthy
  restart: unless-stopped

services:
  api:
    <<: *app
    command: ["/app/shop", "serve"]
    ports: ["127.0.0.1:8080:8080"]     # only the reverse proxy should reach it

  worker:
    <<: *app
    command: ["/app/shop", "queue:work"]

  scheduler:
    <<: *app
    command: ["sh", "-c", "while true; do /app/shop schedule:run; sleep 60; done"]

  migrate:
    <<: *app
    command: ["/app/shop", "migrate"]
    restart: "no"
    profiles: ["tools"]                # only runs when you ask for it

  db:
    image: mariadb:11
    environment:
      MARIADB_DATABASE: shop
      MARIADB_USER: shop
      MARIADB_PASSWORD: ${DB_PASSWORD}
      MARIADB_RANDOM_ROOT_PASSWORD: "1"
    volumes: ["dbdata:/var/lib/mysql"]
    healthcheck:
      test: ["CMD", "healthcheck.sh", "--connect", "--innodb_initialized"]
      interval: 5s
      retries: 20
    restart: unless-stopped

volumes:
  dbdata:
```

Put the secrets in a `.env` file next to `docker-compose.yml` (never
commit it):

```bash
DB_PASSWORD=$(openssl rand -base64 24)
JWT_SECRET=$(openssl rand -base64 32)
```

Remember: the database driver is chosen when you build (the `mysql`,
`postgres` or `sqlite` feature in `Cargo.toml`, see chapter 8), so
`DATABASE_DRIVER` must match it. The app tells you clearly at startup if
it does not.

Deploy:

```bash
docker compose build
docker compose run --rm migrate          # 1. update the database
docker compose up -d api worker scheduler   # 2. start everything
docker compose logs -f api               # watch the request log
```

Scale workers when the queue grows:

```bash
docker compose up -d --scale worker=3
docker compose exec api /app/shop queue:status
```

## 18.5 HTTPS with Caddy (simplest option)

Caddy gets and renews certificates automatically. `Caddyfile`:

```
api.example.com {
    header Strict-Transport-Security "max-age=31536000; includeSubDomains"
    reverse_proxy 127.0.0.1:8080
}
```

HTTPS is the proxy's job, so the HSTS header is set here too. The API
itself already sends `X-Content-Type-Options`, `X-Frame-Options`,
`Referrer-Policy`, `Content-Security-Policy` and `Cache-Control:
no-store` on every response.

To serve a Vue build and the API on one domain (no CORS needed):

```
example.com {
    header Strict-Transport-Security "max-age=31536000; includeSubDomains"
    handle_path /api/* {
        reverse_proxy 127.0.0.1:8080
    }
    handle {
        root * /srv/shop-web/dist
        try_files {path} /index.html
        file_server
    }
}
```

## 18.6 Without Docker: systemd

`/etc/systemd/system/shop.service`:

```ini
[Unit]
Description=shop API
After=network.target

[Service]
User=shop
WorkingDirectory=/opt/shop
EnvironmentFile=/etc/shop.env
ExecStart=/opt/shop/shop serve
Restart=always
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=/opt/shop/storage

[Install]
WantedBy=multi-user.target
```

Make a copy called `shop-worker.service` with
`ExecStart=/opt/shop/shop queue:work`, and add the scheduler to cron:

```
* * * * * cd /opt/shop && set -a && . /etc/shop.env && ./shop schedule:run
```

`/etc/shop.env` (readable by root and `shop` only, `chmod 640`):

```bash
APP_ENV=production
DATABASE_URL=postgres://shop:...@127.0.0.1/shop
JWT_SECRET=...
```

Update steps:

```bash
sudo systemctl stop shop-worker
cp target/release/shop /opt/shop/shop
cd /opt/shop && sudo -u shop env $(cat /etc/shop.env | xargs) ./shop migrate
sudo systemctl restart shop shop-worker
```

## 18.7 After deploying

```bash
curl -i https://api.example.com/hello   # 200, with security headers
BASE=https://api.example.com ./curl.sh  # the full smoke test
```

Check that the response has `Strict-Transport-Security` (from the proxy)
and `X-Content-Type-Options: nosniff` (from the API), that `/me`
without a token answers `401`, and that a request from a foreign origin
gets no CORS headers.

Next: [Large projects and microservices](#19-large-projects-and-microservices).

---

# 19. Large projects and microservices

fornthulani is small, but it is built to grow: the same project layout
works for a weekend API and for a product with many teams. This chapter
shows how to keep a big project clean, and when (and how) to split it
into services.

## 19.1 Start as one well-organized app

Most projects should start as **one** API (a "modular monolith"). It is
faster to build, easier to test and cheaper to run. Split later, when you
have a real reason (a team, a scaling need, a security boundary).

Keep the layers that the generator already gives you:

| Layer | Folder | Rule |
|---|---|---|
| routes | `src/routes/` | URLs and middleware only |
| controllers | `src/controllers/` | read input, call a service, return JSON |
| requests | `src/requests/` | validation rules |
| services | `src/services/` | business rules (no HTTP types) |
| models | `src/models/` | tables and relations |
| policies | `src/policies/` | who may do what |
| observers | `src/observers/` | reactions to data changes |
| jobs | `src/jobs/` | slow or retryable work |

Thin controllers and plain services are the main secret. A service can be
called from a controller, a job, a seeder or a test, and it does not care
which one.

## 19.2 Group by feature when it grows

With 30+ models, group files by business area. Rust modules make this
easy:

```
src/
  billing/
    mod.rs           # pub mod controllers; pub mod models; pub mod routes; ...
    controllers.rs
    models/invoice.rs
    services.rs
    jobs/send_invoice.rs
    routes.rs
  catalog/
    ...
  routes/mod.rs      # calls billing::routes::register(r), catalog::routes::register(r)
```

Rules that keep modules independent:

- a module talks to another one through its **service functions**, not
  through its tables;
- each module registers its own routes, policies and observers from its
  `mod.rs` (`pub fn register(..)`);
- shared things (the `User` model, auth helpers) stay in `src/models/`
  and `src/plugins/`.

If one module is later moved into its own service, you only replace the
service calls with HTTP calls.

For the common split by audience (admin, customer, public API), the
generator does it for you, sharing one model:

```sh
fornthulani g resource Order total:decimal --owned   # /orders
fornthulani g resource admin/Order total:decimal     # /admin/orders
fornthulani g resource user/Order total:decimal      # /user/orders
fornthulani g service billing/invoice
```

Every folder gets its own controllers, requests and route group
(`/admin`, `/user`), so each audience can get its own rules (for example an
admin check in `src/controllers/admin/order.rs`). See
[chapter 32](#generating-into-folders).

## 19.3 Version the API

```rust
router.group("/api/v1", |r| {
    billing::routes::register(r);
    catalog::routes::register(r);
});
```

Never break `/api/v1` for existing clients (mobile apps cannot be updated
on your schedule). Add `/api/v2` next to it for breaking changes.

## 19.4 Splitting into microservices

Each fornthulani app is already a good microservice: one small binary,
JSON only, health-checkable, configured by environment variables, and it
starts in milliseconds.

```
                 +---------------------+
 Vue / mobile -> | gateway / proxy     |
                 +---------------------+
                   |              |
             /api/shop/*     /api/billing/*
                   v              v
            +-----------+   +-----------+
            | shop API  |   | billing   |      each: api + worker
            | (Rust)    |-->| API (Rust)|      service-to-service: API key
            +-----------+   +-----------+
                 |                |
              shop DB         billing DB
```

Create each service with the generator:

```bash
fornthulani new shop    --db postgres
fornthulani new billing --db postgres
```

### Who signs in users

Pick one service (or a dedicated `auth` service) to issue tokens with
`/login`. Give every service the **same `JWT_SECRET`** so that each one
can check the token itself, without calling the auth service on every
request. Tokens are short-lived (15 minutes by default), which limits
the damage if one leaks.

### Calls between services: API keys

For server-to-server calls, use API keys (chapter 10), never a user's
token:

```rust
// in billing: only the shop service may call this
use fornthulani_plugin_auth::prelude::*;

let keys = ApiKeys::new().with_key("shop-service", &cfg.auth.api_key);
router.post("/internal/invoices", internal::create_invoice)
    .with(ApiKeyAuth::new(keys));

// in the controller:
let caller = req.api_key_id()?;   // "shop-service"
```

The shop service sends the key in the `X-API-Key` header. Keys are
stored only as SHA-256 digests and compared in constant time. Generate
them with `openssl rand -base64 32` and give each caller its own key, so
you can revoke one without touching the others.

### One database per service (recommended)

Each service owns its tables, and nobody else writes to them. To change
data of another service, call its API, or dispatch a job.

Sharing one database between services is possible (the ORM does not
care), and it can be a practical first step. If you do it, give each
service its own tables and its own database user with access to those
tables only.

### Jobs per service

Each service runs its own `queue:work` worker and its own scheduler, in
its own database. Use queue names to separate heavy work:

```rust
SendInvoice { invoice_id }.pending().on_queue("mail").dispatch()?;
```

```bash
./billing queue:work --queues 'critical,*'   # critical first, then everything else
./billing queue:work --queues mail           # a worker only for mail
```

## 19.5 Performance tips

- Turn on the slow query log (chapter 15) and add indexes where it
  complains.
- Use `with(..)` to load relations in one query instead of one per row
  (chapter 8).
- Always paginate list routes (`paginate(page, per_page)`), and keep a
  maximum `per_page`.
- Move slow work (emails, PDFs, calls to other APIs) into jobs.
- Raise `max_connections` in `[database]` only when the database can
  take it.
- Build with `--release`. Debug builds are many times slower.

## 19.6 Security in a large system

- every service validates its own input; never trust another service
  blindly;
- policies on every route that touches user data (chapter 11);
- one secret per purpose (JWT, API keys, encryption keys), rotated when
  people leave;
- services listen on a private network; only the proxy is public;
- `cargo audit` in CI for every service.

Next: [Writing plugins](#20-writing-plugins).

---

# 20. Writing plugins

In fornthulani, everything around your controllers is a **plugin**:
logging, CORS, auth, JSON bodies, rate limits. A plugin is simply a
struct that implements the `Middleware` trait. You can write one for
your project in a few minutes, or publish one as a crate for others.

## 20.1 The Middleware trait

```rust
pub trait Middleware: Send + Sync + 'static {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        Ok(None)
    }
    fn after(&self, req: &Request, resp: &mut Response) {}
}
```

| `before` returns | What happens |
|---|---|
| `Ok(None)` | continue to the next middleware and the controller |
| `Ok(Some(resp))` | stop here and send `resp` (for example a cached answer) |
| `Err(e)` | stop here and answer with the error (`401`, `400`, ...) |

`after` runs once the controller has answered, in reverse order, and can
change the response (add headers, for example).

Order:

```
request -> log.before -> cors.before -> auth.before -> controller
response <- log.after <- cors.after  <- auth.after  <-
```

## 20.2 A plugin for your project: `g plugin`

```bash
$ fornthulani g plugin TenantFromHeader
added plugin tenant_from_header
```

This creates `src/plugins/tenant_from_header.rs` with an empty
middleware and adds it to `src/plugins/mod.rs`. Fill it in. This one
reads the tenant from a header, checks it strictly, and makes it
available to controllers:

```rust
// src/plugins/tenant_from_header.rs
use fornthulani::{Middleware, Request, Response, ThulaniError};

#[derive(Debug, Clone)]
pub struct Tenant(pub String);

pub struct TenantFromHeader;

impl Middleware for TenantFromHeader {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        let raw = req.header("x-tenant").unwrap_or("").to_string();
        // Security first: accept only what you expect (an allow-list).
        let ok = !raw.is_empty()
            && raw.len() <= 32
            && raw.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !ok {
            return Err(ThulaniError::BadRequest("missing or invalid X-Tenant header".into()));
        }
        req.extensions.insert(Tenant(raw));   // share it with the controller
        Ok(None)
    }

    fn after(&self, req: &Request, resp: &mut Response) {
        if let Some(t) = req.extensions.get::<Tenant>() {
            resp.extra_headers.push(("X-Tenant".into(), t.0.clone()));
        }
    }
}
```

Use it in a controller:

```rust
use crate::plugins::tenant_from_header::Tenant;

pub fn dashboard(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let tenant = req
        .extensions
        .get::<Tenant>()
        .ok_or_else(|| ThulaniError::Internal("TenantFromHeader is not installed".into()))?;
    Ok(Response::json(Status::OK, &json!({ "tenant": tenant.0 })))
}
```

## 20.3 Turning a plugin on

For **one route** (or a few):

```rust
// src/routes/dashboard.rs
router.get("/dashboard", dashboard::dashboard).with(TenantFromHeader);
```

For **every route**, add it in `src/plugins/mod.rs`:

```rust
pub fn register(server: Server, jwt: Jwt) -> Server {
    logging::init_from_server(&server);
    let server = server.with_middleware(logging::middleware());
    let server = cors::apply(server, crate::config::get());
    let server = server.with_middleware(tenant_from_header::TenantFromHeader);
    auth::init_from_server(server, jwt)
}
```

Keep logging first, so even rejected requests are logged, and CORS
early, so the browser gets CORS headers on errors too.

## 20.4 Sharing a service with controllers: `Provide`

Controllers are plain functions, so they cannot capture variables.
`Provide` puts a value into every request, and `req.provided::<T>()`
reads it back:

```rust
use fornthulani_plugin_auth::prelude::*;   // Provide, AuthRequestExt

#[derive(Clone)]
pub struct Mailer { pub from: String }

// src/plugins/mod.rs
let server = server.with_middleware(Provide(Mailer { from: "shop@example.com".into() }));

// any controller
let mailer = req.provided::<Mailer>()?;   // 500 with a clear message if you forgot Provide
```

The value is cloned for every request, so wrap heavy things in `Arc`.
This is how the generated app shares the `Jwt` signer and the
`PasswordHasher`.

## 20.5 Rules for safe plugins

- **Validate everything** from headers, query strings and bodies with an
  allow-list, and limit lengths.
- **Fail closed**: if something is missing or wrong, return an error.
  Never continue "as anonymous" by mistake.
- **No secrets in errors**: error messages go to the client.
- **Constant time** for comparing secrets (`fornthulani_plugin_auth::secret_eq`).
- **No panics**: return `Err(..)` instead. A panic becomes a `500` and is
  logged, but it is still a bug.
- **Keep `before` fast**: it runs on every request. Move slow work into
  jobs.

## 20.6 A publishable plugin crate: `g package`

To share a plugin between projects or on crates.io:

```bash
$ fornthulani g package tenant
created fornthulani-plugin-tenant

$ cd fornthulani-plugin-tenant
$ cargo test
```

You get a complete crate (edition 2024):

```
fornthulani-plugin-tenant/
  Cargo.toml            # name, licenses, keywords, fornthulani dependency
  README.md             # install, use, testing, publishing
  LICENSE-MIT
  LICENSE-APACHE
  src/lib.rs            # the Tenant middleware + a unit test
  tests/integration.rs  # 3 tests that start a real server
```

Use it from an app:

```toml
[dependencies]
fornthulani-plugin-tenant = { path = "../fornthulani-plugin-tenant" }
```

```rust
server.with_middleware(fornthulani_plugin_tenant::Tenant::new())
```

When it is ready:

```bash
cargo publish --dry-run
cargo publish
```

The `--fornthulani-version 0.2` option makes the crate depend on the
published fornthulani instead of a local path.

## 20.7 The official plugins

Read their source to learn more: each one is small and well commented.

| Crate | What it shows |
|---|---|
| `fornthulani-plugin-log` | `before` + `after`, timing a request |
| `fornthulani-plugin-cors` | short-circuiting with `Ok(Some(resp))` (preflight) |
| `fornthulani-plugin-json-body` | rejecting with `Err(..)` (415, 400) |
| `fornthulani-plugin-auth` | `Provide`, extension traits on `Request` |
| `fornthulani-plugin-policy` | a plugin that is a library, not a middleware |

Next: [Troubleshooting](#21-troubleshooting).

---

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

Next: [Coming from Laravel](#22-coming-from-laravel).

---

# 22. Coming from Laravel

If you know Laravel, you already know most of fornthulani. The ideas are
the same (routes, controllers, form requests, Eloquent-style models,
policies, observers, jobs); only the syntax is Rust. The big difference:
mistakes are found by the compiler **before** the app runs.

## 22.1 Commands

| Laravel | fornthulani |
|---|---|
| `laravel new shop` | `fornthulani new shop --db mysql` |
| `php artisan serve` | `cargo run` |
| `php artisan make:controller` | `fornthulani g controller Order` |
| `php artisan make:model -m` | `fornthulani g model Order total:float note:text?` |
| `php artisan make:migration` | `fornthulani g migration add_status_to_orders` |
| `php artisan make:request` | `fornthulani g request Order total:float` |
| `php artisan make:model -mcr --api` | `fornthulani g resource Order total:float note:text? paid:bool` |
| (owner-only resource, by hand) | `fornthulani g resource Order ... --owned` |
| `php artisan make:policy` | `fornthulani g policy Order` |
| `php artisan make:observer` | `fornthulani g observer Order` |
| `php artisan make:job` | `fornthulani g job SendInvoice` |
| `php artisan make:middleware` | `fornthulani g plugin TenantFromHeader` |
| (a package) | `fornthulani g package tenant` |
| `php artisan migrate` | `cargo run -- migrate` |
| `php artisan migrate --seed` | `cargo run -- migrate --seed` |
| `php artisan migrate:fresh --seed` | `cargo run -- migrate:fresh --seed` |
| `php artisan migrate:rollback` | `cargo run -- migrate:rollback` |
| `php artisan migrate:status` | `cargo run -- migrate:status` |
| `php artisan db:seed` | `cargo run -- db:seed` |
| `php artisan queue:work` | `cargo run -- queue:work` |
| `php artisan queue:failed` / `queue:retry` | `cargo run -- queue:failed` / `queue:retry <id\|all>` |
| `php artisan schedule:run` | `cargo run -- schedule:run` |
| `php artisan schedule:list` | `cargo run -- schedule:list` |
| `php artisan route:list` | read `src/routes/` (one file per resource) |
| `composer require` | `cargo add` |

## 22.2 Files

| Laravel | fornthulani |
|---|---|
| `routes/api.php` | `src/routes/*.rs` |
| `app/Http/Controllers` | `src/controllers/` |
| `app/Http/Requests` | `src/requests/` |
| `app/Models` | `src/models/` |
| `app/Policies` | `src/policies/` |
| `app/Observers` | `src/observers/` |
| `app/Jobs` | `src/jobs/` |
| `app/Http/Middleware` | `src/plugins/` |
| `app/Services` (common practice) | `src/services/` |
| `database/migrations` | `src/migrations/` |
| `database/seeders` | `src/seeders.rs` |
| `config/*.php` + `.env` | `fornthulani.toml` + `.env` |
| `storage/logs/laravel.log` | `storage/logs/app.log` |

## 22.3 Code side by side

### Routes

```php
Route::get('/orders', [OrderController::class, 'index']);
Route::post('/orders', [OrderController::class, 'store'])->middleware('auth:sanctum');
Route::prefix('v1')->group(fn () => ...);
```

```rust
router.get("/orders", order::index);
router.post("/orders", order::store).with(auth::required());
router.group("/v1", |r| { /* ... */ });
```

### Validation

```php
$data = $request->validate(['total' => 'required|numeric', 'note' => 'nullable|string']);
```

```rust
// rules in src/requests/order.rs: .field("total", "required|numeric")
let input: StoreOrder = req.validated()?;     // 422 with errors.<field>
```

The rule strings are the same as Laravel's (`required|email|max:255`,
`unique:users,email`, ...).

### Eloquent vs the ORM

| Eloquent | fornthulani |
|---|---|
| `Order::all()` | `Order::all()?` |
| `Order::find($id)` | `Order::find(id)?` (an `Option`) |
| `Order::findOrFail($id)` | `Order::find_or_fail(id)?` (404) |
| `Order::where('paid', true)->get()` | `Order::query().where_eq("paid", true).get()?` |
| `->where('total', '>', 10)` | `.where_("total", ">", 10)` |
| `->orderByDesc('id')` | `.order_by_desc("id")` |
| `->paginate(20)` | `.paginate(page, 20)?` |
| `Order::create($data)` | `Order::create(&data)?` (only `FILLABLE` columns) |
| `$order->update($data)` | `order.update(&data)?` |
| `$order->delete()` | `order.delete()?` |
| `Post::with('comments')` | `Post::with(&["comments"])` |
| `$fillable`, `$hidden`, `$casts` | `FILLABLE`, `HIDDEN`, `CASTS` |
| `SoftDeletes` | soft deletes + `with_trashed()`, `restore()` |
| `DB::transaction(fn () => ...)` | `Db::transaction(\|tx\| ...)` |

### Policies

```php
$this->authorize('update', $order);
```

```rust
policies::authorize(req, Ability::Update, &order)?;    // 401 / 403
```

Like Laravel, a policy method you did not write **denies**, and so does a
model without any policy. Resources made with `--owned` call `authorize`
for you in the generated controller.

### Observers

```php
class OrderObserver { public function created(Order $order) { ... } }
Order::observe(OrderObserver::class);
```

```rust
impl ModelObserver<Order> for OrderObserver {
    fn created(&self, order: &Order, ex: &dyn Executor) -> OrmResult<()> { /* ... */ Ok(()) }
}
Order::observe(OrderObserver);
```

Returning `Err(OrmError::Rejected("..".into()))` from `creating`,
`updating` or `deleting` stops the change and answers `422` with your
message.

### Jobs

```php
SendInvoice::dispatch($order->id)->onQueue('mail')->delay(now()->addMinutes(5));
```

```rust
SendInvoice { order_id }.pending().on_queue("mail").delay(300).dispatch()?;
```

Chains, batches, unique jobs, retries with backoff and timeouts work as
in Laravel (chapter 14). `dispatch_on(tx)` saves the job in the same
transaction as your data, so a job never runs for data that was rolled
back.

### Scheduler

```php
$schedule->job(new SendDigest)->weekdays()->at('08:00');
```

```rust
Schedule::new().job("digest", "0 8 * * 1-5", || SendDigest {})
```

## 22.4 What is different (and why)

| Topic | Laravel | fornthulani |
|---|---|---|
| Views | Blade | none: JSON API only, use Vue/React/mobile (chapter 16) |
| Speed | PHP per request | compiled binary, no boot per request |
| Errors | found at run time | most found by the compiler |
| Deploy | PHP, extensions, Composer | one binary (chapter 18) |
| Secrets | `APP_KEY` can be weak | the app refuses to start with a short `JWT_SECRET` |
| Mass assignment | `$fillable` or `$guarded` | `FILLABLE` only (an allow-list) |
| Error details | `APP_DEBUG=true` can leak them | never sent to the client, only logged |
| Facades / magic | many | none: every function is a normal import you can jump to |

Back to the [table of contents](README.md).

---

# 23. Complete example: a task board API, from zero to production

This chapter builds a real project from an empty folder: **taskboard**, the
API behind a small Trello-like app. Every command, every file and every
answer below is taken from a project that was built and tested this way.
The finished code is in the repository under
[`examples/taskboard`](../examples/taskboard).

What the API does when we are finished:

- people **register** and **log in** (JWT tokens, rate limited),
- a signed-in user creates **projects**; only the owner may change or
  delete a project,
- a project has **tasks** with a title, notes, a due date, a priority, a
  done flag, an estimate and free-form labels,
- only the owner of the project can add, edit or delete its tasks,
- an **observer** tidies titles and queues a **reminder job** when a task
  gets a due date,
- a **scheduled job** reminds about overdue tasks every morning,
- deleting a project deletes its tasks (**foreign key cascade**),
- everything is checked by **unit tests** and an **end-to-end script**.

You need the tools from [chapter 1](#1-installation): Rust 1.89 or
newer and the `fornthulani` command. Plan about an hour.

Contents:

1. [Create the project](#1-create-the-project)
2. [Look around](#2-look-around)
3. [Design the data](#3-design-the-data)
4. [Generate projects and tasks](#4-generate-projects-and-tasks)
5. [Delete tasks with their project](#5-delete-tasks-with-their-project)
6. [Relations between the models](#6-relations-between-the-models)
7. [Registration](#7-registration)
8. [Ownership rules (policies)](#8-ownership-rules-policies)
9. [Two extra endpoints](#9-two-extra-endpoints)
10. [An observer: on create, on update](#10-an-observer-on-create-on-update)
11. [Background jobs and the scheduler](#11-background-jobs-and-the-scheduler)
12. [Try the API by hand](#12-try-the-api-by-hand)
13. [Automated checks](#13-automated-checks)
14. [Switch to PostgreSQL or MariaDB](#14-switch-to-postgresql-or-mariadb)
15. [A frontend](#15-a-frontend)
16. [Production](#16-production)
17. [What you built](#17-what-you-built)

---

## 1. Create the project

```sh
$ fornthulani new taskboard --db sqlite
created taskboard (API + sqlite + auth + logging)

  cd taskboard
  cargo run -- migrate --seed
  cargo run

  secrets (JWT, CSRF, API key) were written to .env, which is gitignored
$ cd taskboard
```

We start with SQLite because it needs no server: the database is a single
file, `app.db`. Section 14 moves the same code to PostgreSQL or MariaDB by
changing one line.

The first build downloads and compiles the dependencies, which takes a
minute or two. Later builds take a few seconds.

```sh
$ cargo run -- migrate --seed
Migrated: 00000000000001_create_jobs_tables
Migrated: 00000000000002_add_job_chains
Migrated: 20260101000001_create_users_table
Seeded: DemoUserSeeder

$ cargo run
listening on http://127.0.0.1:8080 (development)
```

In a second terminal:

```sh
$ curl -s http://127.0.0.1:8080/hello
{"message":"hello, fornthulani","from":"fornthulani"}
```

Stop the server with `Ctrl+C`. You will restart it after each step.

## 2. Look around

The important folders (chapter 3 explains every file):

```text
taskboard/
├── .env                  secrets: JWT_SECRET, CSRF_SECRET, API_KEY (never commit)
├── fornthulani.toml      settings without secrets
├── curl.sh               smoke test that came with the project
└── src/
    ├── main.rs           the commands: serve, migrate, queue:work, ...
    ├── config.rs         reads fornthulani.toml + .env + environment
    ├── routes/           URL -> controller function
    ├── controllers/      what each endpoint does
    ├── requests/         input structs + validation rules
    ├── models/           one struct per table
    ├── migrations/       table definitions, run in order
    ├── policies/         who may do what
    ├── observers/        code that runs on create / update / delete
    ├── jobs/             background work + the schedule
    └── seeders.rs        demo data
```

You already have a `users` table, `POST /login`, `GET /me`, a demo user
(`demo@example.com` / `hunter2hunter2`) and a `SendWelcomeEmail` job that
the user observer queues when a user is created.

## 3. Design the data

Two tables, in the generator's field syntax (`name:type`, `?` means
"may be empty"). Every type is described in [chapter 24](#24-model-field-types).

**projects**

| Field | Type | Why |
|---|---|---|
| `user_id` | added by `--owned` | the owner, taken from the login token |
| `name` | `string` | required, max 255 characters |
| `description` | `text?` | long text, optional |
| `archived` | `bool` | defaults to `false` |

**tasks**

| Field | Type | Why |
|---|---|---|
| `project_id` | `foreign` | must point to an existing project |
| `title` | `string` | required |
| `notes` | `text?` | optional long text |
| `due_on` | `date?` | optional `YYYY-MM-DD` |
| `priority` | `integer` | required, higher number = more urgent |
| `done` | `bool` | defaults to `false` |
| `estimate_hours` | `decimal?` | for example `1.5` |
| `labels` | `json?` | for example `["design", "urgent"]` |

## 4. Generate projects and tasks

```sh
$ fornthulani g resource Project name:string description:text? archived:bool --owned
added resource Project -> /projects
  policy src/policies/project_policy.rs
  migration 20261118104437_create_projects_table
  cargo run -- migrate && cargo run

$ fornthulani g resource Task project_id:foreign title:string notes:text? due_on:date? priority:integer done:bool estimate_hours:decimal? labels:json?
added resource Task -> /tasks
  policy src/policies/task_policy.rs
  migration 20261118104438_create_tasks_table
  cargo run -- migrate && cargo run
```

Each `resource` command wrote six things and registered them for you:

| File | What it contains |
|---|---|
| `src/migrations/m..._create_tasks_table.rs` | the `CREATE TABLE` |
| `src/models/task.rs` | the `Task` struct, fillable columns, casts |
| `src/requests/task.rs` | `StoreTask` and `UpdateTask` with validation rules |
| `src/controllers/task.rs` | `index`, `show`, `store`, `update`, `destroy` |
| `src/routes/task.rs` | the five routes; writes need a login token |
| `src/policies/task_policy.rs` | who may update and delete |

`--owned` added a `user_id` column to projects. The controller fills it
from the token, never from the request body, and the policy lets only the
owner update or delete.

The migration the generator wrote for tasks:

```rust
// src/migrations/m20261118104438_create_tasks_table.rs
use fornthulani_plugin_orm::{Executor, OrmResult, Schema};

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::create(db, "tasks", |t| {
        t.id();
        t.foreign_id("project_id").constrained("projects");
        t.index(&["project_id"]);
        t.string("title", 255);
        t.text("notes").nullable();
        t.date("due_on").nullable();
        t.integer("priority");
        t.boolean("done").default(false);
        t.decimal("estimate_hours", 12, 2).nullable();
        t.json("labels").nullable();
        t.timestamps();
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::drop_if_exists(db, "tasks")
}
```

And the validation rules it derived from the types:

```rust
// src/requests/task.rs (StoreTask)
Rules::new()
    .field("project_id", "required|integer|exists:projects,id")
    .field("title", "required|string|max:255")
    .field("notes", "nullable|string")
    .field("due_on", "nullable|date")
    .field("priority", "required|integer")
    .field("done", "nullable|boolean")
    .field("estimate_hours", "nullable|numeric")
    .field("labels", "nullable|array")
```

`UpdateTask` has the same rules with `sometimes|` in front: on `PATCH`,
only the fields that were sent are checked and written. Sending `null`
clears a nullable field (`{"due_on": null}`); `UpdateTask::NULLABLE` lists
the fields that may be cleared.

Create the tables:

```sh
$ cargo run -- migrate
Migrated: 20261118104437_create_projects_table
Migrated: 20261118104438_create_tasks_table
```

The API already works. The rest of the chapter adds the business rules.

## 5. Delete tasks with their project

When a project is deleted, its tasks should go too. The database does
that for us if the foreign key says so. In the tasks migration, add
`.cascade_on_delete()`:

```rust
t.foreign_id("project_id").constrained("projects").cascade_on_delete();
```

Because the table already exists, rebuild the database (development only;
in production you would write a new migration instead, see chapter 9):

```sh
$ cargo run -- migrate:fresh --seed
```

Other choices: `.null_on_delete()` (the column must be nullable) and
`.restrict_on_delete()` (refuse to delete a project that still has tasks;
the API answers `409 Conflict`).

## 6. Relations between the models

Tell the models how they are connected, so you can load a project with its
tasks in one call.

`src/models/project.rs`: add two optional fields that are only filled when
you ask for them, and the relation:

```rust
use fornthulani_plugin_orm::{Model, Relation};

use crate::models::task::Task;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: Option<i64>,
    /// Owner (`users.id`). Not fillable: set from the signed-in user.
    pub user_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub archived: bool,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,

    /// Filled by `.with(&["tasks"])` or `project.load(&["tasks"])`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks: Option<Vec<Task>>,
    /// Filled by `.with_count(&["tasks"])`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks_count: Option<i64>,
}

impl Model for Project {
    const TABLE: &'static str = "projects";
    const FILLABLE: &'static [&'static str] = &["name", "description", "archived"];
    const HIDDEN: &'static [&'static str] = &[];
    const BOOLS: &'static [&'static str] = &["archived"];

    fn id(&self) -> Option<i64> {
        self.id
    }

    fn relations() -> Vec<Relation> {
        vec![Relation::has_many::<Task>("tasks", "project_id")]
    }
}
```

`src/models/task.rs`: the generator already wrote the struct and the
casts. Add the way back:

```rust
fn relations() -> Vec<Relation> {
    vec![Relation::belongs_to::<crate::models::project::Project>("project", "project_id")]
}
```

(and `Relation` in the import: `use fornthulani_plugin_orm::{Cast, Model, Relation};`).

The generated `Task` model, for reference:

```rust
pub struct Task {
    pub id: Option<i64>,
    pub project_id: i64,
    pub title: String,
    pub notes: Option<String>,
    pub due_on: Option<String>,
    pub priority: i64,
    pub done: bool,
    pub estimate_hours: Option<f64>,
    pub labels: Option<serde_json::Value>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl Model for Task {
    const TABLE: &'static str = "tasks";
    const FILLABLE: &'static [&'static str] =
        &["project_id", "title", "notes", "due_on", "priority", "done", "estimate_hours", "labels"];
    const HIDDEN: &'static [&'static str] = &[];
    const BOOLS: &'static [&'static str] = &["done"];
    const CASTS: &'static [(&'static str, Cast)] =
        &[("due_on", Cast::Date), ("estimate_hours", Cast::Float), ("labels", Cast::Json)];
    // ...
}
```

Why the field types are what they are (`Option<String>` for a date,
`f64` for a decimal, `serde_json::Value` for JSON) is explained in
[chapter 24](#24-model-field-types).

## 7. Registration

The project only has `/login`. Add `POST /register`.

New file `src/requests/register.rs`:

```rust
use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

/// Input for `POST /register`.
#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterInput {
    pub email: String,
    pub password: String,
}

impl FormRequest for RegisterInput {
    fn rules() -> Rules {
        Rules::new()
            .field("email", "required|email|max:255|unique:users,email")
            // `confirmed`: the client must also send `password_confirmation`
            .field("password", "required|string|min:12|max:128|confirmed")
    }
}
```

Register the module in `src/requests/mod.rs`:

```rust
pub mod register;
```

Add the controller function to `src/controllers/auth.rs`:

```rust
use crate::requests::register::RegisterInput;

/// POST /register -> 201 with the new user (without the password hash).
pub fn register(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: RegisterInput = req.validated()?;
    let hasher = req.provided::<PasswordHasher>()?;
    let user = User::create(&json!({
        "email": input.email.to_lowercase(),
        "password_hash": hasher.hash(&input.password)?,
    }))?;
    Ok(user.json_response(Status::CREATED))
}
```

And the route in `src/routes/auth.rs`, with the same strict rate limit as
login (5 per minute per IP by default) so nobody can create accounts in a
loop:

```rust
router
    .post("/register", auth::register)
    .with(RateLimit::per_minute(crate::config::get().auth.login_rate_per_minute))
    .name("register");
```

Security notes:

- passwords are hashed with Argon2id; the hash is in `User::HIDDEN`, so it
  never appears in a response,
- `unique:users,email` answers `422` for a taken email; the database also
  has a unique index, so two requests at the same time cannot both win,
- the user observer queues `SendWelcomeEmail` for every new user.

## 8. Ownership rules (policies)

The project policy generated by `--owned` is already right: everyone can
read, signed-in users can create, only the owner can update or delete, and
`restore` / `force_delete` are not written, so they are denied.

```rust
// src/policies/project_policy.rs (generated)
fn update(&self, user: &User, item: &Project) -> Decision {
    Decision::allow_if(user.id == Some(item.user_id))
}

fn delete(&self, user: &User, item: &Project) -> Decision {
    Decision::allow_if(user.id == Some(item.user_id))
}
```

A task has no owner of its own: it belongs to whoever owns its project.
Edit `src/policies/task_policy.rs`:

```rust
use fornthulani_plugin_orm::Model;
use fornthulani_plugin_policy::{Ability, Decision, Policy};

use crate::models::project::Project;
use crate::models::task::Task;
use crate::models::user::User;

pub struct TaskPolicy;

impl Policy<User, Task> for TaskPolicy {
    fn before(&self, _user: &User, _ability: Ability) -> Option<Decision> {
        None
    }

    fn view_any(&self, _user: &User) -> Decision {
        Decision::Allow
    }

    fn view(&self, _user: &User, _item: &Task) -> Decision {
        Decision::Allow
    }

    fn create(&self, _user: &User) -> Decision {
        Decision::Allow
    }

    /// Only the owner of the task's project.
    fn update(&self, user: &User, item: &Task) -> Decision {
        owns_project(user, item.project_id)
    }

    /// Only the owner of the task's project.
    fn delete(&self, user: &User, item: &Task) -> Decision {
        owns_project(user, item.project_id)
    }
}

/// `Allow` when `user` owns project `project_id`. A missing project (or a
/// database error) denies: never allow by accident.
pub fn owns_project(user: &User, project_id: i64) -> Decision {
    match Project::find(project_id) {
        Ok(Some(project)) => Decision::allow_if(user.id == Some(project.user_id)),
        _ => Decision::deny(),
    }
}
```

The policy protects existing tasks. Two more holes remain, and they are
the kind attackers look for:

1. creating a task in **someone else's** project,
2. moving your task **into** someone else's project with `PATCH`.

Close both in `src/controllers/task.rs`:

```rust
use crate::policies;
use crate::policies::task_policy::owns_project;

/// POST /tasks
pub fn store(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let user = policies::authorize_class::<Task>(req, Ability::Create)?;
    let input: StoreTask = req.validated()?;
    // A task can only be added to one of your own projects.
    owns_project(&user, input.project_id).into_result()?;
    let item = Task::create(&input)?;
    Ok(item.json_response(Status::CREATED))
}

/// PUT|PATCH /tasks/:id
pub fn update(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let mut item = Task::find_or_fail(params.parse("id")?)?;
    let user = policies::authorize(req, Ability::Update, &item)?;
    let input: UpdateTask = req.validated()?;
    // Moving a task: the new project must be yours too.
    if let Some(project_id) = input.project_id {
        owns_project(&user, project_id).into_result()?;
    }
    item.update(&changes(req, &input)?)?;
    Ok(item.json_response(Status::OK))
}
```

`into_result()` turns a `Decision` into `Ok(())` or `403 Forbidden`.

The order of the checks matters and is the same everywhere: **find**
(404) → **authorize** (401 / 403) → **validate** (422) → **write**.

Test the project policy without a database or a server, at the end of
`src/policies/project_policy.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: i64) -> User {
        User {
            id: Some(id),
            email: format!("u{id}@example.com"),
            password_hash: String::new(),
            created_at: None,
            updated_at: None,
        }
    }

    fn project(owner: i64) -> Project {
        Project {
            id: Some(1),
            user_id: owner,
            name: "Demo".into(),
            description: None,
            archived: false,
            created_at: None,
            updated_at: None,
            tasks: None,
            tasks_count: None,
        }
    }

    #[test]
    fn only_the_owner_can_change_a_project() {
        assert!(ProjectPolicy.update(&user(1), &project(1)).is_allowed());
        assert!(!ProjectPolicy.update(&user(2), &project(1)).is_allowed());
        assert!(!ProjectPolicy.delete(&user(2), &project(1)).is_allowed());
    }

    #[test]
    fn force_delete_is_never_allowed() {
        assert!(!ProjectPolicy.force_delete(&user(1), &project(1)).is_allowed());
    }
}
```

```sh
$ cargo test
test policies::project_policy::tests::force_delete_is_never_allowed ... ok
test policies::project_policy::tests::only_the_owner_can_change_a_project ... ok
test result: ok. 2 passed; 0 failed
```

## 9. Two extra endpoints

A board shows the tasks of one project, and a summary with a count. Add to
`src/controllers/project.rs` (and `use crate::models::task::Task;` at the
top):

```rust
/// GET /projects/:id/tasks?done=false&page=1
pub fn tasks(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let project = Project::find_or_fail(params.parse("id")?)?;
    let page = req.query_param("page").and_then(|p| p.parse().ok()).unwrap_or(1);
    let done = req.query_param("done").map(|d| d == "true" || d == "1");

    let results = project
        .related::<Task>("tasks")
        .when(done.is_some(), |q| q.where_eq("done", done.unwrap_or(false)))
        .order_by("priority", "desc")
        .order_by("id", "asc")
        .paginate(page, 20)?;
    Ok(results.json_response())
}

/// GET /projects/:id/summary -> the project with its tasks and a count
pub fn summary(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let id: i64 = params.parse("id")?;
    let project = Project::with(&["tasks"])
        .with_count(&["tasks"])
        .where_eq("id", id)
        .first_or_fail()?;
    Ok(project.json_response(Status::OK))
}
```

What happens here:

- `params.parse("id")?` answers `400` when the id is not a number,
- `related::<Task>("tasks")` starts a query on the project's tasks; you can
  keep adding conditions,
- `when(cond, ..)` adds the filter only when `?done=` was sent,
- every value goes to the database as a bound parameter, never pasted
  into the SQL,
- `with(&["tasks"])` loads all tasks in **one** extra query (no N+1),
  `with_count` adds `tasks_count`.

Routes, in `src/routes/project.rs`:

```rust
router.get("/projects/:id/tasks", project::tasks).name("projects.tasks");
router.get("/projects/:id/summary", project::summary).name("projects.summary");
```

## 10. An observer: on create, on update

```sh
$ fornthulani g observer Task
added observer TaskObserver (src/observers/task_observer.rs)
```

The generated file has every hook with comments. Keep the three we need:

```rust
use fornthulani_plugin_jobs::Job;
use fornthulani_plugin_orm::{Executor, ModelObserver, OrmResult};
use serde_json::{Map, Value};

use crate::jobs::send_task_reminder::SendTaskReminder;
use crate::models::task::Task;

pub struct TaskObserver;

impl ModelObserver<Task> for TaskObserver {
    /// Before INSERT: tidy the title before it is stored.
    fn creating(&self, attrs: &mut Map<String, Value>, _ex: &dyn Executor) -> OrmResult<()> {
        if let Some(Value::String(title)) = attrs.get_mut("title") {
            *title = title.trim().to_string();
        }
        Ok(())
    }

    /// After INSERT: a task with a due date gets a reminder job.
    /// `dispatch_on(ex)` puts the job in the same transaction as the task.
    fn created(&self, item: &Task, ex: &dyn Executor) -> OrmResult<()> {
        if let (Some(id), Some(_)) = (item.id, &item.due_on) {
            SendTaskReminder { task_id: id }.dispatch_on(ex)?;
        }
        fornthulani_plugin_log::info!("task {:?} created in project {}", item.id, item.project_id);
        Ok(())
    }

    /// After UPDATE: log when a task is completed.
    fn updated(&self, item: &Task, _ex: &dyn Executor) -> OrmResult<()> {
        if item.done {
            fornthulani_plugin_log::info!("task {:?} is done", item.id);
        }
        Ok(())
    }
}
```

The generator already registered it in `src/observers/mod.rs`:

```rust
crate::models::task::Task::observe(task_observer::TaskObserver);
```

The hooks run in this order (the same as in Laravel):

- create: `saving` → `creating` → INSERT → `created` → `saved`
- update: `saving` → `updating` → UPDATE → `updated` → `saved`
- delete: `deleting` → DELETE → `deleted`

Returning `Err(..)` from a hook cancels the write.

## 11. Background jobs and the scheduler

Two jobs: one sends a reminder for one task, the other runs every morning
and queues reminders for all overdue tasks.

```sh
$ fornthulani g job SendTaskReminder
added job SendTaskReminder (src/jobs/send_task_reminder.rs)
$ fornthulani g job RemindOverdueTasks
added job RemindOverdueTasks (src/jobs/remind_overdue_tasks.rs)
```

`src/jobs/send_task_reminder.rs`:

```rust
use fornthulani_plugin_jobs::{Job, JobContext, JobError};
use fornthulani_plugin_orm::Model;
use serde::{Deserialize, Serialize};

use crate::models::task::Task;

/// Reminds the project owner about one task.
/// Queued by `TaskObserver::created` and by `RemindOverdueTasks`.
#[derive(Debug, Serialize, Deserialize)]
pub struct SendTaskReminder {
    pub task_id: i64,
}

impl Job for SendTaskReminder {
    const NAME: &'static str = "send_task_reminder";
    const MAX_ATTEMPTS: u32 = 5;

    /// One pending reminder per task, however often it is dispatched.
    fn unique_key(&self) -> Option<String> {
        Some(format!("task-reminder:{}", self.task_id))
    }

    fn run(&self, _ctx: &JobContext<'_>) -> Result<(), JobError> {
        let Some(task) = Task::find(self.task_id)? else {
            return Ok(()); // deleted in the meantime: nothing to do
        };
        if task.done {
            return Ok(());
        }
        // Send an e-mail / push notification here. Return
        // `Err(JobError::retry(e))` on a temporary failure.
        fornthulani_plugin_log::channel!("reminders")
            .info(format!("reminder: task {} \"{}\" is due {:?}", self.task_id, task.title, task.due_on));
        Ok(())
    }
}
```

Rules for job fields: keep them small (ids, not whole models) and never
put secrets in them, because they are stored as JSON in the `jobs` table.
The job loads fresh data when it runs.

`src/jobs/remind_overdue_tasks.rs`:

```rust
use fornthulani_plugin_jobs::{Job, JobContext, JobError};
use fornthulani_plugin_orm::Model;
use serde::{Deserialize, Serialize};

use crate::jobs::send_task_reminder::SendTaskReminder;
use crate::models::task::Task;

/// Every morning (see `schedule()` in `src/jobs/mod.rs`): queue a reminder
/// for each open task whose due date has passed.
#[derive(Debug, Serialize, Deserialize)]
pub struct RemindOverdueTasks {}

impl Job for RemindOverdueTasks {
    const NAME: &'static str = "remind_overdue_tasks";

    fn run(&self, _ctx: &JobContext<'_>) -> Result<(), JobError> {
        let today = &fornthulani_plugin_orm::now_iso()[..10]; // YYYY-MM-DD (UTC)
        let overdue = Task::query()
            .where_eq("done", false)
            .where_not_null("due_on")
            .where_("due_on", "<", today)
            .get()?;
        for task in overdue {
            if let Some(id) = task.id {
                SendTaskReminder { task_id: id }.dispatch()?;
            }
        }
        Ok(())
    }
}
```

Dates stored as `YYYY-MM-DD` sort correctly as text, so `<` works the
same on SQLite, PostgreSQL and MariaDB.

Put it on the schedule in `src/jobs/mod.rs` (both jobs are already
registered there by the generator):

```rust
pub fn schedule() -> Schedule {
    Schedule::new()
        // 08:00 UTC every day
        .job("overdue-reminders", "0 8 * * *", || remind_overdue_tasks::RemindOverdueTasks {})
}
```

Give reminders their own log file in `fornthulani.toml`:

```toml
[[logging.channels]]
name = "reminders"
path = "storage/logs/reminders.log"
mirror_to_app = true
```

Run it. The API, the worker and the scheduler are the **same binary**:

```sh
$ cargo run -- schedule:list
overdue-reminders            0 8 * * *

$ cargo run -- queue:status          # what is waiting, running, failed
$ cargo run -- queue:work            # the worker, keep it running
$ cargo run -- queue:work --once     # or: run what is ready, then exit
```

`schedule:run` checks the schedule once and queues what is due. In
production, cron or a systemd timer calls it every minute (chapter 18).
To try it now without waiting until 08:00, override the expression for one
run with an environment variable:

```sh
$ JOBS_SCHEDULE_OVERDUE_REMINDERS="every minute" cargo run -- schedule:run
$ cargo run -- queue:work --once
$ cat storage/logs/reminders.log
```

The schedule is safe to run on many machines at once: every task gets a
unique key per minute, so it is queued only once.

## 12. Try the API by hand

Start the server (`cargo run`) and, in another terminal, follow along.

Register and log in:

```sh
$ curl -s -X POST localhost:8080/register -H 'content-type: application/json' \
    -d '{"email":"ann@example.com","password":"correct-horse-battery","password_confirmation":"correct-horse-battery"}'
{"created_at":"2026-11-18T10:44:52Z","email":"ann@example.com","id":2,"updated_at":"2026-11-18T10:44:52Z"}

$ curl -s -X POST localhost:8080/login -H 'content-type: application/json' \
    -d '{"email":"ann@example.com","password":"correct-horse-battery"}'
{"expires_in":900,"token":"eyJhbGciOiJIUzI1NiIs...","token_type":"Bearer"}

$ TOKEN=eyJhbGciOiJIUzI1NiIs...      # paste your token
$ H=(-H "authorization: Bearer $TOKEN" -H 'content-type: application/json')
```

Create a project and a task:

```sh
$ curl -s -X POST localhost:8080/projects "${H[@]}" -d '{"name":"Website relaunch"}'
{"archived":false,"created_at":"...","description":null,"id":1,"name":"Website relaunch","updated_at":"...","user_id":2}

$ curl -s -X POST localhost:8080/tasks "${H[@]}" \
    -d '{"project_id":1,"title":"  Write the copy ","priority":2,"due_on":"2026-01-15","estimate_hours":1.5,"labels":["content"]}'
{"created_at":"...","done":false,"due_on":"2026-01-15","estimate_hours":1.5,"id":1,
 "labels":["content"],"notes":null,"priority":2,"project_id":1,"title":"Write the copy","updated_at":"..."}
```

The title came back trimmed (the observer), `labels` came back as a real
JSON array and `estimate_hours` as a number (the casts), and a reminder
job is now waiting in the queue.

What happens when things go wrong:

```sh
# no token
$ curl -s -X POST localhost:8080/tasks -H 'content-type: application/json' -d '{}'
{"message":"missing bearer token"}                                        # 401

# a project that does not exist, and a date that does not exist
$ curl -s -X POST localhost:8080/tasks "${H[@]}" -d '{"project_id":999,"title":"x","priority":1,"due_on":"2026-02-30"}'
{"errors":{"due_on":["The due on field must be a valid date."],
           "project_id":["The selected project id is invalid."]},
 "message":"The selected project id is invalid. (and 1 more error)"}      # 422

# somebody else's project (log in as demo@example.com and try)
{"message":"forbidden: This action is unauthorized."}                     # 403

# sorting by a column that is not allowed
$ curl -s 'localhost:8080/tasks?sort=password'
{"message":"bad request: invalid query parameter"}                        # 400
```

The exact wording of each message is listed in [chapter 27](#27-reference-validation)
and [chapter 28](#28-reference-http-requests-responses-routing-server).

Edit, clear, list, summarise, delete:

```sh
$ curl -s -X PATCH localhost:8080/tasks/1 "${H[@]}" -d '{"done":true}'        # 200
$ curl -s -X PATCH localhost:8080/tasks/1 "${H[@]}" -d '{"due_on":null}'      # 200, due_on is null
$ curl -s 'localhost:8080/projects/1/tasks?done=false'                        # paginated list
$ curl -s localhost:8080/projects/1/summary                                   # project + tasks + tasks_count
$ curl -s -X DELETE localhost:8080/projects/1 "${H[@]}"                       # 204, tasks deleted too
$ curl -s localhost:8080/tasks/1                                              # 404
```

A paginated list looks like this:

```json
{
  "data": [ { "id": 1, "title": "Write the copy", "...": "..." } ],
  "meta": { "page": 1, "per_page": 20, "total": 1, "last_page": 1 }
}
```

## 13. Automated checks

The example contains `check.sh`, an end-to-end script that runs every
case from section 12 against a running server and checks the status
codes. Copy it from [`examples/taskboard/check.sh`](../examples/taskboard/check.sh).

```sh
$ cargo run -- migrate:fresh --seed
$ cargo run &
$ ./check.sh
  ok   register
  ok   register again: 422
  ok   create project
  ok   create task
  ok   observer trimmed the title
  ok   task without token: 401
  ok   task in someone else's project: 403
  ok   unknown project: 422
  ok   bad date: 422
  ok   other user edits: 403
  ok   owner edits
  ok   clear the due date
  ok   due_on is now null
  ok   open tasks of project
  ok   project summary
  ok   summary counts the tasks
  ok   sort by unknown column: 400
  ok   delete project (tasks go too)
  ok   task is gone
passed 16, failed 0
```

Run `cargo test` for the unit tests and `./check.sh` before every
release. In CI, run both (chapter 17 has a GitHub Actions file).

## 14. Switch to PostgreSQL or MariaDB

The code does not change. Create a database (chapter 1), then:

1. in `Cargo.toml`, change the feature of `fornthulani-plugin-orm` and
   `fornthulani-plugin-jobs` from `"sqlite"` to `"postgres"` or `"mysql"`,
2. in `fornthulani.toml` (or `.env`), set the driver and the URL:

```toml
[database]
driver = "postgres"          # or "mysql" for MySQL 8+ / MariaDB 10.5+
url = "postgres://taskboard:change-me@127.0.0.1:5432/taskboard"
```

Better: keep the password out of the file and use the environment:

```sh
DATABASE_DRIVER=postgres
DATABASE_URL=postgres://taskboard:change-me@127.0.0.1:5432/taskboard
```

```sh
$ cargo run -- migrate --seed
$ cargo run
$ ./check.sh
passed 16, failed 0
```

The types map to the right column for each database automatically:
`json` becomes `JSONB` on PostgreSQL and `JSON` on MariaDB, `decimal`
becomes `NUMERIC(12,2)` / `DECIMAL(12,2)`, and so on. The full table is in
[chapter 24](#24-model-field-types).

Starting a new project directly on another database is one flag:
`fornthulani new taskboard --db postgres` (or `--db mysql`).

## 15. A frontend

The API is ready for a Vue.js, React, Svelte or mobile client.

1. allow your frontend's origin in `fornthulani.toml`:

   ```toml
   [cors]
   allowed_origins = ["http://localhost:5173"]
   ```

2. log in with `POST /login`, keep the token in memory, send it as
   `Authorization: Bearer <token>`,
3. on `401`, send the user back to the login page; on `422`, show
   `errors[field][0]` next to each form field.

[Chapter 16](#16-using-it-with-vuejs-or-any-frontend) has a complete Vue 3 client with a login
form, an API helper and error handling.

## 16. Production

Short version (details in [chapter 18](#18-deployment)):

```sh
$ cargo build --release
$ APP_ENV=production ./target/release/taskboard migrate
$ APP_ENV=production ./target/release/taskboard            # the API
$ APP_ENV=production ./target/release/taskboard queue:work # the worker
# cron, every minute:
* * * * * cd /srv/taskboard && APP_ENV=production ./target/release/taskboard schedule:run
```

With `APP_ENV=production`:

- the demo seeder refuses to run, and `migrate:fresh`, `migrate:reset`,
  `migrate:refresh` and `migrate:rollback` need `--force`,
- the startup refuses a `JWT_SECRET` shorter than 32 bytes,
- errors never contain internal details; they go to the log,
- every response carries security headers (`nosniff`, `no-referrer`,
  `X-Frame-Options: DENY`, a strict CSP, `Cache-Control: no-store`).

Put a reverse proxy (Caddy, nginx) in front for HTTPS. Secrets live in the
environment or a secrets manager, never in the repository.

## 17. What you built

| Feature | Where | Chapter |
|---|---|---|
| Tables, columns, foreign keys | `src/migrations/` | [9](#9-migrations-and-seeders), [25](#25-reference-schema-and-migrations) |
| Models, casts, relations | `src/models/` | [8](#8-database-and-models), [24](#24-model-field-types), [26](#26-reference-models-and-queries) |
| Validation | `src/requests/` | [7](#7-validation), [27](#27-reference-validation) |
| Endpoints | `src/controllers/`, `src/routes/` | [5](#5-routing), [6](#6-controllers-requests-and-responses), [28](#28-reference-http-requests-responses-routing-server) |
| Register, login, tokens, rate limits | `controllers/auth.rs` | [10](#10-authentication), [29](#29-reference-authentication-and-security) |
| Ownership rules | `src/policies/` | [11](#11-authorization-with-policies), [31](#31-reference-policies-and-observers) |
| On create / on update | `src/observers/` | [13](#13-observers-and-model-events), [31](#31-reference-policies-and-observers) |
| Queue, retries, schedule | `src/jobs/` | [14](#14-jobs-queues-and-scheduling), [30](#30-reference-jobs-queues-and-scheduling) |
| Settings and commands | `fornthulani.toml`, `src/main.rs` | [4](#4-configuration-and-secrets), [32](#32-reference-configuration-and-commands) |

Ideas to continue on your own:

- make reads private: add `.with(auth::required())` to the `GET` routes
  and `policies::authorize(req, Ability::View, &item)?` in `show`, and
  return only the user's own projects in `index` with
  `.where_eq("user_id", user.id)`,
- add soft deletes to tasks (`t.soft_deletes()` and
  `const SOFT_DELETES: bool = true;`) and a restore endpoint,
- send real e-mails from `SendTaskReminder` and let the worker retry on
  failures,
- version the API under `/api/v1` with a route group (chapter 5).

Next: [Model field types](#24-model-field-types)

---

# 24. Model field types

Every column of your API passes through four places. This chapter shows,
for each type, what you write in each of them and what the client sees.

```text
generator field   ->  migration column  ->  model field (Rust)  ->  JSON in / out
title:string          t.string(..)          pub title: String       "title": "Hi"
```

1. **Generator types**: what you type after `fornthulani g resource`
2. **Migration columns** and the SQL they become on each database
3. **Rust field types** in the model struct
4. **Casts**: how values are converted between the database and Rust
5. **Nullable fields** and `Option`
6. **Dates and times**
7. **Money and decimals**
8. **JSON, lists and enums**
9. **Secret columns**: hashed and encrypted
10. **Relation fields**
11. **Choosing a type**: quick advice

---

## 1. Generator types

```sh
$ fornthulani g resource Product name:string price:decimal stock:integer active:bool tags:json? released_on:date?
```

The syntax is `name:type`. Add `?` to make the column nullable
(`notes:text?`). Field names must be `snake_case`. The generator refuses
reserved names (`id`, `created_at`, `updated_at`, `deleted_at`) because it
adds those itself.

| Type (aliases) | Rust field | Migration column | Cast | Validation rule |
|---|---|---|---|---|
| `string` | `String` | `t.string(name, 255)` | none | `string\|max:255` |
| `text` | `String` | `t.text(name)` | none | `string` |
| `email` | `String` | `t.string(name, 255)` | none | `string\|email\|max:255` |
| `integer` (`int`) | `i64` | `t.integer(name)` | none | `integer` |
| `bigint` (`big_integer`) | `i64` | `t.big_integer(name)` | none | `integer` |
| `float` | `f64` | `t.float(name)` | none | `numeric` |
| `decimal` (`money`) | `f64` | `t.decimal(name, 12, 2)` | `Cast::Float` | `numeric` |
| `bool` (`boolean`) | `bool` | `t.boolean(name).default(false)` | in `BOOLS` | `boolean` |
| `date` | `String` | `t.date(name)` | `Cast::Date` | `date` |
| `datetime` (`timestamp`) | `String` | `t.timestamp(name)` | `Cast::DateTime` | `date` |
| `json` | `serde_json::Value` | `t.json(name)` | `Cast::Json` | `array` |
| `uuid` | `String` | `t.uuid(name)` | none | `uuid` |
| `foreign` (`references`) | `i64` | `t.foreign_id(name).constrained(table)` + index | none | `integer\|exists:<table>,id` |

Notes:

- On `POST` (`Store<Model>`) every non-nullable field gets `required|`
  in front, nullable fields get `nullable|`. A `bool` is never required:
  when it is not sent, the database default (`false`) is used.
- On `PATCH` (`Update<Model>`) every rule starts with `sometimes|`: a
  field that is not sent is not checked and not written.
- `foreign` fields must end in `_id`. `author_id:foreign` points to the
  `authors` table (the name without `_id`, in plural). A nullable foreign
  key (`author_id:foreign?`) is set to `NULL` when the parent is deleted.
- `json` fields are left out of the `?sort=` allow-list (sorting by a
  JSON document makes no sense and is slow).

The generator is a starting point. Everything it writes is plain Rust that
you can change; the rest of this chapter explains what each part means.

## 2. Migration columns and SQL

These are the methods of the table blueprint (`t` in
`Schema::create(db, "products", |t| { ... })`) and the SQL each one
becomes. You never write the SQL yourself; it is shown so you know exactly
what is in your database.

| Blueprint | SQLite | PostgreSQL | MySQL / MariaDB |
|---|---|---|---|
| `t.id()` | `INTEGER PRIMARY KEY AUTOINCREMENT` | `BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY` | `BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY` |
| `t.string(n, len)` | `VARCHAR(len)` | `VARCHAR(len)` | `VARCHAR(len)` |
| `t.text(n)` | `TEXT` | `TEXT` | `LONGTEXT` |
| `t.integer(n)` | `INTEGER` | `INTEGER` | `INT` |
| `t.big_integer(n)` | `BIGINT` | `BIGINT` | `BIGINT` |
| `t.foreign_id(n)` | `BIGINT` | `BIGINT` | `BIGINT` |
| `t.float(n)` | `REAL` | `DOUBLE PRECISION` | `DOUBLE` |
| `t.decimal(n, p, s)` | `NUMERIC(p,s)` | `NUMERIC(p,s)` | `DECIMAL(p,s)` |
| `t.boolean(n)` | `BOOLEAN` | `BOOLEAN` | `BOOLEAN` |
| `t.date(n)` | `TEXT` | `DATE` | `DATE` |
| `t.timestamp(n)` | `TEXT` | `TIMESTAMPTZ` | `DATETIME(6)` |
| `t.json(n)` | `TEXT` | `JSONB` | `JSON` |
| `t.uuid(n)` | `VARCHAR(36)` | `UUID` | `CHAR(36)` |
| `t.binary(n)` | `BLOB` | `BYTEA` | `LONGBLOB` |
| `t.timestamps()` | `created_at` + `updated_at`, nullable timestamps | same | same |
| `t.soft_deletes()` | `deleted_at`, nullable timestamp | same | same |

Details:

- `decimal` precision `p` is clamped to 1..38, the largest value every
  database accepts.
- `integer` is 32-bit on PostgreSQL and MySQL (up to 2 147 483 647). For
  counters that can grow past that, or any id, use `big_integer`.
- Every column is `NOT NULL` unless you add `.nullable()`.
- `t.strict()` makes a SQLite table `STRICT` (SQLite then refuses a text
  in an integer column, like the other databases do). It is ignored on
  PostgreSQL and MySQL.

Column modifiers (chain them after the column):

| Modifier | Meaning |
|---|---|
| `.nullable()` | the column may be `NULL` |
| `.default(value)` | default value: `.default(0)`, `.default(false)`, `.default("draft")` |
| `.use_current()` | default to the current time (timestamps) |
| `.unique()` | unique index on this column |
| `.constrained("users")` / `.references("users", "id")` | foreign key to `users.id` |
| `.cascade_on_delete()` | delete the row when the parent is deleted |
| `.null_on_delete()` | set to `NULL` when the parent is deleted (needs `.nullable()`) |
| `.restrict_on_delete()` | refuse to delete a parent that still has rows (`409`) |

The complete schema API (indexes, changing tables, renaming) is in
[chapter 25](#25-reference-schema-and-migrations).

## 3. Rust field types

A model is a normal Rust struct with `Serialize` and `Deserialize`. Rows
are read as JSON first and then deserialized into your struct, so any
type serde understands works, as long as it matches the JSON the column
produces.

| Column holds | Use in Rust | JSON |
|---|---|---|
| the id | `Option<i64>` (`None` before insert) | `1` |
| text, varchar, uuid | `String` | `"abc"` |
| integer, bigint, foreign key | `i64` (or `i32`, `u32` if you are sure) | `42` |
| float, double | `f64` | `1.5` |
| decimal | `f64` with `Cast::Float`, or `String` with `Cast::String` (section 7) | `19.99` or `"19.99"` |
| boolean | `bool` (add the column to `BOOLS`) | `true` |
| date | `String` or `chrono::NaiveDate` | `"2026-01-15"` |
| timestamp | `String` or `chrono::DateTime<Utc>` | `"2026-01-15T10:30:00Z"` |
| json | `serde_json::Value`, or your own struct | any JSON |
| one of a fixed list | your own `enum` with `Cast::Enum` (section 8) | `"draft"` |
| binary | `Vec<u8>` | array of bytes |
| nullable column | `Option<T>` of the above | `null` or a value |

Why `i64` and not `i32`? JSON numbers from the database arrive as 64-bit
integers; `i64` fits every integer column on every database. Smaller
types work too, but a value that does not fit fails to deserialize
(`500`), so only use them when the column cannot hold bigger values.

Very large integers: JavaScript numbers are exact only up to
2^53 - 1 (9 007 199 254 740 991). If a browser client must read bigger
numbers exactly, send them as strings (`Cast::String` on the column and a
`String` field).

### The model constants

```rust
impl Model for Product {
    const TABLE: &'static str = "products";
    // Mass assignment: only these keys are written by create() / update().
    const FILLABLE: &'static [&'static str] = &["name", "price", "stock", "active", "tags"];
    // Never sent to clients by public_json() / json_response().
    const HIDDEN: &'static [&'static str] = &["internal_note"];
    // Boolean columns: SQLite stores 0/1, these turn them back into true/false.
    const BOOLS: &'static [&'static str] = &["active"];
    // Conversions between the database and Rust (section 4).
    const CASTS: &'static [(&'static str, Cast)] = &[("price", Cast::Float), ("tags", Cast::Json)];

    fn id(&self) -> Option<i64> {
        self.id
    }
}
```

Other constants and their defaults: `PRIMARY_KEY = "id"`,
`TIMESTAMPS = true` (fill `created_at` / `updated_at`),
`SOFT_DELETES = false`, `PER_PAGE = 15`, `CONNECTION = None` (use the
default database), `MORPH_NAME` (for polymorphic relations). They are all
listed in [chapter 26](#26-reference-models-and-queries).

`FILLABLE` is an allow-list: a column that is not in it is silently
ignored by `create()` and `update()`, so a client can never set
`user_id`, `is_admin` or `id` by sending them. To write such a column
from your own code, use `force_create` or `save`.

## 4. Casts

A cast converts a value when it is **read** from the database and, for
most casts, when it is **written**. Casts make every database give the
same JSON.

| Cast | Read (database → Rust / JSON) | Write (Rust / JSON → database) |
|---|---|---|
| `Cast::Bool` | `0/1`, `"t"/"f"`, `"true"/"false"` → `true/false` | as is |
| `Cast::Int` | numeric strings, floats → integer | as is |
| `Cast::Float` | numeric strings (PostgreSQL `NUMERIC`), integers → float | as is |
| `Cast::String` | numbers → string (keeps money exact) | as is |
| `Cast::Json` | JSON text → JSON value (PostgreSQL JSONB is already JSON) | objects and arrays → JSON text / JSONB |
| `Cast::DateTime` | any timestamp → `YYYY-MM-DDTHH:MM:SSZ` (UTC) | accepts `YYYY-MM-DD HH:MM:SS`, fractions, `+hh:mm` offsets, unix seconds; stored normalised to UTC |
| `Cast::Date` | → `YYYY-MM-DD` (a timestamp keeps its date) | normalised to `YYYY-MM-DD` |
| `Cast::Array` | `"a,b,c"` → `["a","b","c"]` | list → comma-separated text (items may not contain commas) |
| `Cast::IntArray` | `"1,2,3"` → `[1,2,3]` | list of integers → text |
| `Cast::Enum(&[..])` | as is | refuses values that are not in the list |
| `Cast::Hashed` | as is (the hash) | Argon2id hash of the value |
| `Cast::Encrypted` | decrypted value | encrypted with XChaCha20-Poly1305 |

Safety rules built in:

- a read cast never panics: a value it cannot parse is left as it is,
- a write cast that cannot convert a value (a date that does not exist,
  a value not in an enum list) stops the write with `400 Bad Request`. Use
  validation rules (`date`, `in:...`) so the client gets a clear `422`
  first,
- write casts run for `create`, `update`, `save` and friends. Bulk and raw
  writes (`insert_many`, `upsert`, `Db::statement`) skip them: convert the
  values yourself there.

`BOOLS` is a shortcut for `Cast::Bool` on many columns. Use either.

## 5. Nullable fields and `Option`

| Migration | Rust field | JSON |
|---|---|---|
| `t.text("notes")` | `pub notes: String` | `"notes": "..."` (never null) |
| `t.text("notes").nullable()` | `pub notes: Option<String>` | `"notes": null` or `"notes": "..."` |

Rules:

- a nullable column must be an `Option` in Rust, otherwise reading a
  `NULL` fails,
- a non-nullable column may still be `Option` in Rust, for example `id`
  and the timestamps, which are `None` before the first save,
- in requests, `Option` means "may be missing". The generated
  `Store<Model>` uses `Option` for nullable fields and for booleans
  (which have a default),
- in `PATCH` requests, every field is `Option`: a field that is missing is
  not changed. Sending `null` for a nullable field clears it
  (`{"due_on": null}`); sending `null` for a required field is a `422`.
  `Update<Model>::NULLABLE` lists the fields that may be cleared.

To keep `null` fields out of a response, add
`#[serde(skip_serializing_if = "Option::is_none")]` to the field.

## 6. Dates and times

Two column types:

| | `date` | `datetime` / `timestamp` |
|---|---|---|
| Holds | a calendar day | an exact moment |
| JSON | `"2026-01-15"` | `"2026-01-15T10:30:00Z"` |
| Example | birthday, due date | `published_at`, `paid_at` |
| Cast | `Cast::Date` | `Cast::DateTime` |

How fornthulani handles time, on every database:

- **always UTC.** A client may send `"2026-12-02T09:00:00+01:00"`; it is
  stored and returned as `"2026-12-02T08:00:00Z"`. Convert to local time
  in the frontend,
- `created_at` and `updated_at` are filled automatically
  (`TIMESTAMPS = true`) in the same format,
- the `date` validation rule checks the calendar: `2026-02-30` and
  `2025-02-29` are refused, `2024-02-29` is accepted,
- dates in `YYYY-MM-DD` and timestamps in this format sort correctly as
  text, so `where_("due_on", "<", "2026-01-01")` and
  `order_by("published_at", "desc")` work the same everywhere,
- the current time: `fornthulani_plugin_orm::now_iso()` returns
  `YYYY-MM-DDTHH:MM:SSZ`; today is `&now_iso()[..10]`.

Filtering by parts of a date:

```rust
Post::query().where_year("published_at", "=", 2026).get()?;
Post::query().where_month("published_at", ">=", 6).get()?;
Post::query().where_date("published_at", "=", "2026-12-24").get()?;
Post::query().where_between("published_at", "2026-01-01", "2026-12-31T23:59:59Z").get()?;
```

### Using chrono types

`String` is enough for most APIs. If you want to compute with dates in
Rust, use [chrono](https://docs.rs/chrono) types in the model. Add the
dependency:

```toml
chrono = { version = "0.4", default-features = false, features = ["serde", "clock"] }
```

and change the fields (keep the casts):

```rust
pub born_on: Option<chrono::NaiveDate>,          // Cast::Date
pub starts_at: chrono::DateTime<chrono::Utc>,    // Cast::DateTime
pub created_at: Option<chrono::DateTime<chrono::Utc>>,
```

The JSON stays the same. Request structs can keep `String` fields: the
`date` rule validates them and the cast normalises them on write.

## 7. Money and decimals

Floating-point numbers (`f64`) cannot hold every decimal exactly
(`0.1 + 0.2` is `0.30000000000000004`). For an estimate in hours that does
not matter. For money it does. Three options, from simplest to most
exact:

| Option | Column | Rust | JSON | Use for |
|---|---|---|---|---|
| A. `decimal` + `f64` (what the generator writes) | `decimal(12,2)` | `f64` with `Cast::Float` | `19.99` | estimates, ratings, measures |
| B. integer cents | `big_integer("price_cents")` | `i64` | `1999` | **money** (recommended) |
| C. `decimal` + `String` | `decimal(12,2)` | `String` with `Cast::String` | `"19.99"` | money when you must show exact decimals |

Option B in practice:

```rust
// migration
t.big_integer("price_cents");
t.string("currency", 3).default("EUR");

// model
pub price_cents: i64,
pub currency: String,

// request rules
.field("price_cents", "required|integer|min:0")
.field("currency", "required|string|size:3|uppercase")
```

Sums and totals stay exact (`Order::query().sum("price_cents")`), and the
frontend divides by 100 for display.

## 8. JSON, lists and enums

### JSON documents

```rust
// migration
t.json("settings").nullable();
// model
pub settings: Option<serde_json::Value>,
const CASTS: &'static [(&'static str, Cast)] = &[("settings", Cast::Json)];
// rule
.field("settings", "nullable|array")   // `array` accepts a JSON object or array
```

On SQLite the document is stored as text, on PostgreSQL as `JSONB`, on
MySQL as `JSON`; with the cast, the client always gets real JSON back.

A typed struct instead of `serde_json::Value`:

```rust
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    pub theme: String,
    pub notifications: bool,
}

pub settings: Option<Settings>,   // still Cast::Json
```

Querying inside a document:

```rust
User::query().where_json("settings->theme", "=", "dark").get()?;
User::query().order_by_json("settings->theme", "asc").get()?;
```

Validate nested keys with wildcards and dots:

```rust
.field("settings.theme", "required|in:light,dark")
.field("items.*.qty", "required|integer|min:1")
```

### Simple lists

For a short list of tags, a JSON array is the best choice
(`labels:json?`, as in the [tutorial](#23-complete-example-a-task-board-api-from-zero-to-production)). If the
list must be stored as plain text, `Cast::Array` stores `["a","b"]` as
`"a,b"` (`Vec<String>`), and `Cast::IntArray` does the same for numbers
(`Vec<i64>`). Items may not contain commas.

### Enums (a fixed list of values)

```rust
// migration
t.string("status", 20).default("draft");

// model
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    Published,
    Archived,
}

pub status: Status,
const CASTS: &'static [(&'static str, Cast)] =
    &[("status", Cast::Enum(&["draft", "published", "archived"]))];

// request rule: the client gets a clear 422
.field("status", "required|in:draft,published,archived")
```

Three layers protect the column: the validation rule (`422` for clients),
the cast (refuses any other value, even from your own code) and the Rust
enum (the compiler checks every `match`).

## 9. Secret columns: hashed and encrypted

### Hashed (one-way)

For values you only need to **check**, never read back: passwords, API
tokens, recovery codes.

Enable the ORM feature first, in `Cargo.toml`:
`fornthulani-plugin-orm = { ..., features = ["sqlite", "validation", "hashing"] }`.

```rust
const CASTS: &'static [(&'static str, Cast)] = &[("password", Cast::Hashed)];
const HIDDEN: &'static [&'static str] = &["password"];

User::create(&json!({ "email": email, "password": plain }))?;   // stored as an Argon2id hash
let ok = fornthulani_plugin_orm::verify_hash(plain, &user.password);
```

A value that already looks like an Argon2 hash is kept as it is, so
saving a loaded model does not hash the hash again. The generated `users`
table hashes in the controller with `PasswordHasher` instead (chapter 10);
both use Argon2id.

### Encrypted (two-way)

For values you need to **read** but must not leak if the database is
stolen: IBANs, phone numbers, third-party API tokens.

Enable the ORM feature `"encryption"` in `Cargo.toml` (as above).

```rust
const CASTS: &'static [(&'static str, Cast)] = &[("iban", Cast::Encrypted)];
const HIDDEN: &'static [&'static str] = &["iban"];

// once at startup, a 32-byte key from the environment (never in the code)
fornthulani_plugin_orm::Db::set_encryption_key(key_bytes);
```

The value is encrypted with XChaCha20-Poly1305 and a fresh random nonce
on every write, and decrypted when read. Because every write is
different, you cannot search an encrypted column with `where_*`. Keep the
key in a secrets manager; losing it means losing the data.

Always add secret columns to `HIDDEN` as well, so they never appear in an
API response.

## 10. Relation fields

A relation is not a column. To include related rows in JSON, add an
optional field that is only filled when you ask for it:

```rust
pub struct Project {
    // ... columns ...

    /// has_many: filled by `.with(&["tasks"])` or `project.load(&["tasks"])`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks: Option<Vec<Task>>,

    /// filled by `.with_count(&["tasks"])`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks_count: Option<i64>,
}

pub struct Task {
    // ... columns ...

    /// belongs_to / has_one: a single model
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<Box<Project>>,
}
```

The rules:

- the field name is the relation name; the count is `<name>_count`
  (`with_sum("tasks", "estimate_hours")` gives `tasks_sum_estimate_hours`),
- `has_many` / `belongs_to_many` → `Option<Vec<R>>`,
- `belongs_to` / `has_one` → `Option<R>`, or `Option<Box<R>>` when two
  models point to each other (Rust needs the `Box` for a recursive type),
- always `#[serde(default, skip_serializing_if = "Option::is_none")]`, so
  the field is empty when not loaded and the struct can still be saved.

Relations themselves (`has_many`, `belongs_to`, `belongs_to_many`,
`has_many_through`, `morph_many`, ...) are explained in
[chapter 8](#8-database-and-models) and listed in
[chapter 26](#26-reference-models-and-queries).

## 11. Choosing a type

| You want to store | Use |
|---|---|
| a name, title, slug | `string` |
| an article body, a description | `text` |
| an email address | `email` (and `unique:` in the rule if it must be unique) |
| a count, a quantity, a position | `integer` |
| an id from another system, a big counter | `bigint` |
| a link to another table | `foreign` |
| yes / no | `bool` |
| a price | `bigint` cents (section 7) |
| an estimate, a rating, a weight | `decimal` or `float` |
| a day | `date` |
| a moment | `datetime` |
| a fixed choice (`draft`, `published`) | `string` + `Cast::Enum` + `in:` rule |
| free-form settings, tags | `json` |
| a public id that cannot be guessed | `uuid` |
| a password, an API token | hashed (section 9) |
| personal data you must read back | encrypted (section 9) |

Next: [Reference: schema and migrations](#25-reference-schema-and-migrations)

---

# 25. Reference: schema and migrations

Everything you can write in a migration, and every migration command.
The guided introduction is [chapter 9](#9-migrations-and-seeders); the
column types and their SQL are in [chapter 24](#2-migration-columns-and-sql).

## A migration file

```sh
$ fornthulani g migration add_status_to_posts
added migration 20261118110108_add_status_to_posts
```

creates `src/migrations/m20261118110108_add_status_to_posts.rs` and
registers it in `src/migrations/mod.rs`:

```rust
use fornthulani_plugin_orm::{Executor, OrmResult, Schema};

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "posts", |t| {
        t.string("status", 20).default("draft");
        t.index(&["status"]);
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "posts", |t| {
        t.drop_index(&["status"]);
        t.drop_column("status");
    })
}
```

- `up` makes the change, `down` undoes it. Always write `down`, so
  `migrate:rollback` works.
- Migrations run in the order of their names. The timestamp prefix keeps
  them in the order you created them; the generator always gives a new
  migration a later timestamp than the existing ones.
- Each migration runs **in a transaction** (also on PostgreSQL; MySQL
  cannot roll back `CREATE` / `ALTER`, so keep MySQL migrations small).
  If it fails, nothing of it is applied.
- Never edit a migration that already ran in production. Write a new one.

The list in `src/migrations/mod.rs`:

```rust
pub fn all() -> Vec<Migration> {
    let mut all = vec![
        Migration::new("20260101000001_create_users_table", m20260101000001_create_users_table::up, m20260101000001_create_users_table::down),
        Migration::new("20261118110108_add_status_to_posts", m20261118110108_add_status_to_posts::up, m20261118110108_add_status_to_posts::down),
    ];
    all.extend(fornthulani_plugin_jobs::migrations()); // the `jobs` tables
    all
}
```

A migration that must not run in a transaction (PostgreSQL
`CREATE INDEX CONCURRENTLY`, SQLite `VACUUM`):

```rust
Migration::new("2026..._big_index", m2026..._big_index::up, m2026..._big_index::down).without_transaction(),
```

## `Schema`: tables

| Function | What it does |
|---|---|
| `Schema::create(db, "posts", \|t\| { .. })` | `CREATE TABLE` with the columns and indexes in the closure |
| `Schema::table(db, "posts", \|t\| { .. })` | change an existing table: add columns, drop / rename columns, add / drop indexes |
| `Schema::drop(db, "posts")` | `DROP TABLE` (error if it does not exist) |
| `Schema::drop_if_exists(db, "posts")` | `DROP TABLE IF EXISTS` |
| `Schema::rename(db, "posts", "articles")` | rename a table |
| `Schema::has_table(db, "posts")` | `Ok(true)` if the table exists |
| `Schema::has_column(db, "posts", "status")` | `Ok(true)` if the column exists |
| `Schema::drop_all_tables(db)` | drop everything (used by `migrate:fresh`; refused in production) |

Every table and column name is checked: only letters, digits and `_`
are accepted, so a name can never inject SQL.

## `Blueprint`: columns

| Method | Column |
|---|---|
| `t.id()` | auto-increment primary key `id` (64-bit) |
| `t.string(name, len)` | `VARCHAR(len)` |
| `t.text(name)` | long text |
| `t.integer(name)` | 32-bit integer (SQLite: 64-bit) |
| `t.big_integer(name)` | 64-bit integer |
| `t.foreign_id(name)` | 64-bit integer for a foreign key; chain `.constrained(table)` |
| `t.float(name)` | double-precision float |
| `t.decimal(name, precision, scale)` | exact decimal, e.g. `decimal("price", 12, 2)` |
| `t.boolean(name)` | boolean |
| `t.date(name)` | date |
| `t.timestamp(name)` | date and time (UTC) |
| `t.json(name)` | JSON document |
| `t.uuid(name)` | UUID |
| `t.binary(name)` | bytes |
| `t.add_column(name, ColumnType::..)` | any type by value |
| `t.timestamps()` | nullable `created_at` and `updated_at` |
| `t.soft_deletes()` | nullable `deleted_at` (for `SOFT_DELETES = true`) |
| `t.strict()` | SQLite `STRICT` table (types enforced); ignored elsewhere |

## `ColumnDef`: modifiers

Chain after a column: `t.string("email", 255).unique();`

| Modifier | Effect |
|---|---|
| `.nullable()` | allow `NULL` (every column is `NOT NULL` otherwise) |
| `.default(v)` | default value; `v` is a number, bool or string |
| `.use_current()` | default to the current timestamp |
| `.unique()` | unique index on this column |
| `.constrained("users")` | foreign key to `users.id` |
| `.references("users", "uuid")` | foreign key to another column |
| `.cascade_on_delete()` (= `.on_delete_cascade()`) | delete this row when the parent is deleted |
| `.null_on_delete()` | set to `NULL` when the parent is deleted |
| `.restrict_on_delete()` | refuse to delete the parent while rows point to it (`409 Conflict`) |

Foreign keys are enforced on all three databases (on SQLite,
fornthulani turns `PRAGMA foreign_keys` on for every connection).

## Indexes

| Method | Index |
|---|---|
| `t.index(&["user_id"])` | index named `idx_<table>_<cols>` |
| `t.index(&["user_id", "created_at"])` | composite index |
| `t.add_index(&[..])` | same as `index` (reads better in `Schema::table`) |
| `t.index_named("posts_by_author", &["user_id"])` | index with your own name |
| `t.unique_index(&["user_id", "slug"])` | unique over several columns |
| `t.drop_index("idx_posts_status")` or `t.drop_index(&["status"])` | drop by name or by columns (`Schema::table` only) |

Index every foreign key and every column you filter or sort by often.

## Changing a table

```rust
Schema::table(db, "users", |t| {
    t.string("display_name", 100).nullable();   // add a column
    t.rename_column("name", "full_name");       // rename
    t.drop_column("legacy_flag");               // drop
    t.index(&["display_name"]);                 // add an index
})
```

- A new column on a table that already has rows must be `.nullable()` or
  have a `.default(..)`.
- On SQLite, dropping a column that is unique or a foreign key rebuilds
  the table automatically.
- Changing the type of an existing column: add a new column, copy the
  data in the same migration (`Db::statement` or the query builder), drop
  the old column, rename the new one.

## Data in migrations

```rust
use fornthulani_plugin_orm::{Executor, OrmResult, Query, Schema, pairs_from_json};
use serde_json::json;

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "posts", |t| {
        t.string("status", 20).default("draft");
    })?;
    // existing published posts get the new status
    Query::new("posts")
        .where_not_null("published_at")
        .update_on(db, pairs_from_json(&json!({ "status": "published" }))?)?;
    Ok(())
}
```

Use `Query::new("table")` (not your model) in migrations: a model may
change later, a migration must keep working as it was written.

## Seeders

```rust
// src/seeders.rs
use fornthulani_plugin_orm::{Executor, Model, OrmResult, Query, Seeder};
use serde_json::json;

pub fn all() -> Vec<Box<dyn Seeder>> {
    vec![Box::new(DemoUserSeeder), Box::new(CategorySeeder)]
}

pub struct CategorySeeder;

impl Seeder for CategorySeeder {
    fn run(&self, db: &dyn Executor) -> OrmResult<()> {
        for name in ["News", "Guides", "Releases"] {
            if !Query::new(Category::TABLE).where_eq("name", name).exists_on(db)? {
                Category::create_on(db, &json!({ "name": name }))?;
            }
        }
        Ok(())
    }
}
```

- Seeders run in the order of `all()`, each in its own transaction:
  a seeder that fails leaves no half-written data.
- Make them safe to run twice (check before inserting, as above).
- `is_production()` is `true` when `APP_ENV=production`. The generated
  demo seeder refuses to run there; do the same for any seeder with
  test passwords.

## Commands

All of them are `cargo run -- <command>` in development, or
`./target/release/<app> <command>` on a server.

| Command | What it does | In production |
|---|---|---|
| `migrate` | run the migrations that have not run yet | allowed |
| `migrate --seed` | migrate, then run all seeders | allowed (your seeders decide) |
| `migrate:status` | list every migration with `Ran` / `Pending`, batch and time | allowed |
| `migrate:rollback` | undo the last batch (one `migrate` run) | needs `--force` |
| `migrate:rollback --step=N` | undo the last N migrations | needs `--force` |
| `migrate:reset` | undo every migration | needs `--force` |
| `migrate:refresh` | reset, then migrate again | needs `--force` |
| `migrate:fresh` | drop all tables, then migrate (does not run `down`) | needs `--force` |
| `migrate:fresh --seed` | the same, then seed | needs `--force` |
| `db:seed` | run all seeders | allowed (your seeders decide) |
| `db:seed --class=CategorySeeder` | run one seeder | allowed |

Output examples:

```sh
$ cargo run -- migrate:status
Ran      00000000000001_create_jobs_tables  (batch 1, 2026-11-18T10:58:12Z)
Ran      20260101000001_create_users_table  (batch 1, 2026-11-18T10:58:12Z)
Pending  20261118110108_add_status_to_posts

$ APP_ENV=production ./target/release/blog migrate:fresh
refusing `migrate:fresh` in production: it deletes data (add --force)
```

Migration history is stored in the `migrations` table. Run `migrate`
from one place during a deploy (a release step or one container), not
from every server at once.

## Programmatic use

The commands above call the `Migrator`; you can call it from tests:

| Method | Same as |
|---|---|
| `Migrator::new(migrations).seeders(seeders)` | build it (the app does this in `migrations::migrator()`) |
| `.run(conn)` | `migrate` |
| `.run_and_seed(conn)` | `migrate --seed` |
| `.rollback(conn)` / `.rollback_steps(conn, n)` | `migrate:rollback` |
| `.reset(conn)`, `.refresh(conn)`, `.fresh(conn)` | the commands of the same name (refused in production) |
| `.fresh_force(conn)` | `migrate:fresh --force` |
| `.seed(conn)`, `.seed_one(conn, "Name")` | `db:seed` |
| `.status(conn)`, `.status_detailed(conn)` | `migrate:status` |

Next: [Reference: models and queries](#26-reference-models-and-queries)

---

# 26. Reference: models and queries

Every model constant, model method, query method and database function,
grouped by what you want to do. The guided introduction is
[chapter 8](#8-database-and-models); field types are in
[chapter 24](#24-model-field-types).

Imports used on this page:

```rust
use fornthulani_plugin_orm::{Cast, Db, Model, Query, Relation};
use serde_json::json;
```

Every method that touches the database returns `OrmResult<T>`. In a
controller, `?` turns an error into the right HTTP answer (see
[Errors](#errors) at the end).

## Model constants

| Constant | Default | Meaning |
|---|---|---|
| `TABLE` | required | table name |
| `PRIMARY_KEY` | `"id"` | primary key column |
| `TIMESTAMPS` | `true` | fill `created_at` / `updated_at` automatically |
| `SOFT_DELETES` | `false` | `delete()` sets `deleted_at` instead of deleting; queries skip deleted rows |
| `FILLABLE` | `&[]` | columns `create()` / `update()` may write; anything else is ignored (deny by default) |
| `HIDDEN` | `&[]` | columns never included in `public_json()` / `json_response()` |
| `BOOLS` | `&[]` | boolean columns (SQLite stores 0/1) |
| `CASTS` | `&[]` | conversions per column ([chapter 24](#4-casts)) |
| `PER_PAGE` | `15` | default page size |
| `CONNECTION` | `None` | named connection to use instead of the default |
| `MORPH_NAME` | table name | the type stored in polymorphic relations |

Methods you implement:

| Method | Required | Meaning |
|---|---|---|
| `fn id(&self) -> Option<i64>` | yes | return the primary key |
| `fn relations() -> Vec<Relation>` | no | the model's relations |
| `fn global_scope(q: Query) -> Query` | no | a condition added to every query (e.g. `q.where_eq("tenant_id", ..)`) |
| `fn boot()` | no | runs once before the first query; register observers here |
| `creating`, `created`, `updating`, `updated`, `saving`, `saved`, `deleting`, `deleted`, `restoring`, `restored` | no | event hooks inside the model; observers ([chapter 31](#31-reference-policies-and-observers)) are usually cleaner |

## Reading

| Call | Returns | Notes |
|---|---|---|
| `Post::all()` | `Vec<Post>` | avoid on big tables; paginate instead |
| `Post::find(1)` | `Option<Post>` | |
| `Post::find_or_fail(1)` | `Post` | `404` if missing |
| `Post::find_many(&[3, 1, 2])` | `Vec<Post>` | in the order of the ids |
| `Post::first_where(&json!({"slug": "hello"}))` | `Option<Post>` | |
| `Post::query()...get()` | `Vec<Post>` | the query builder, below |
| `Post::with(&["author"])` | builder | start a query that eager-loads relations |
| `Post::with_trashed()` / `Post::only_trashed()` | builder | soft deletes: include / only deleted rows |
| `Post::has("comments")` / `Post::doesnt_have("comments")` | builder | posts with / without comments |
| `Post::where_has("comments", \|q\| q.where_eq("approved", true))` | builder | posts with at least one approved comment |
| `Post::paginate(page, per_page)` | `Page<Post>` | see [Pagination](#pagination) |
| `post.fresh()` | `Option<Post>` | read the row again |

## Creating

| Call | Notes |
|---|---|
| `Post::create(&input)` | only `FILLABLE` keys are written; returns the saved model with its id |
| `Post::force_create(&json!({..}))` | writes every key; only with values you control (e.g. `user_id` from the token) |
| `Post::first_or_create(&search, &extra)` | find by `search`, or create with `search` + `extra` |
| `Post::first_or_new(&search, &extra)` | the same, without saving |
| `Post::update_or_create(&search, &values)` | update the match, or create it |
| `Post::insert_many(&[json!({..}), ..])` | one `INSERT` for many rows; no events, no casts |
| `Post::insert_get_ids(&rows)` | the same, returns the new ids |
| `Post::upsert(&rows, &["slug"], &["title"])` | insert, or update `title` when `slug` exists |
| `post.replicate()` | a copy without id and timestamps, not saved yet |

`input` can be any `Serialize` value: your `Store<Model>` struct, a
`json!({..})`, a `HashMap`.

## Updating

| Call | Notes |
|---|---|
| `post.update(&input)` | only `FILLABLE` keys; fires `updating` / `updated`; updates the struct |
| `post.title = "New".into(); post.save()` | saves every field (inserts if `id` is `None`) |
| `post.increment("views", 1)` / `post.decrement("stock", 2)` | atomic `SET views = views + 1` |
| `post.touch()` | set `updated_at` to now |
| `Post::query().where_eq("draft", true).update(&json!({"draft": false}))` | many rows at once; returns the count |

## Deleting

| Call | Notes |
|---|---|
| `post.delete()` | soft delete if `SOFT_DELETES`, else a real `DELETE` |
| `post.force_delete()` | real `DELETE`, even with soft deletes |
| `post.restore()` | undo a soft delete |
| `Post::destroy(&[1, 2, 3])` | delete by ids |
| `Post::query().where_(..).delete()` | many rows |
| `Post::prune_deleted(Duration::from_secs(30 * 86400))` | permanently remove rows soft-deleted more than 30 days ago |
| `Post::truncate()` | empty the table |

An `update()` or `delete()` on a query **without any condition** is
refused, so a missing `where` cannot wipe a table. To really touch every
row, say so: `Post::query().all_rows().delete()`.

## The query builder

`Post::query()` returns a `Builder<Post>`. Chain conditions, then finish
with a terminal method (`get`, `first`, `count`, `paginate`, ...).

```rust
let posts = Post::query()
    .where_eq("published", true)
    .where_("views", ">=", 100)
    .where_like("title", "%rust%")
    .order_by("created_at", "desc")
    .limit(10)
    .get()?;
```

Every value is sent as a bound parameter. Column names are checked
(letters, digits, `_`, `.`), so they can never inject SQL either.

### Conditions

| Method | SQL |
|---|---|
| `where_eq(col, v)` | `col = ?` |
| `where_(col, op, v)` | `op` is one of `=` `!=` `<>` `<` `<=` `>` `>=` `like` `not like` `ilike` `not ilike` |
| `or_where(col, op, v)`, `or_where_eq(col, v)` | `OR ...` |
| `where_all(&json!({"a": 1, "b": 2}))` | `a = 1 AND b = 2` |
| `where_like(col, "%x%")`, `or_where_like` | case-insensitive `LIKE` on every database |
| `where_in(col, [1, 2])`, `or_where_in`, `where_not_in` | `IN (...)` (at most 10 000 values by default, `max_in_list(n)` to change) |
| `where_any_of(col, vals)` | same as `where_in` |
| `where_null(col)`, `where_not_null(col)`, `or_where_null`, `or_where_not_null` | `IS NULL` |
| `where_between(col, lo, hi)`, `where_not_between` | `BETWEEN` |
| `where_column("updated_at", ">", "created_at")`, `or_where_column` | compare two columns |
| `where_any(&["title", "body"], "like", "%x%")` | any of the columns matches |
| `where_all_of(&["a", "b"], ">", 0)` | all of the columns match |
| `where_group(\|q\| q.where_eq(..).or_where_eq(..))`, `or_where_group`, `where_nested` | parentheses |
| `where_date(col, op, "2026-01-01")` | compare the date part |
| `where_year(col, op, 2026)`, `where_month`, `where_day` | compare a part of a date |
| `where_time(col, op, "12:00:00")` | compare the time part |
| `where_json("meta->color", op, v)` | a key inside a JSON column |
| `where_full_text(&["title", "body"], "rust orm")`, `where_full_text_lang(.., "english")` | full-text search (PostgreSQL / MySQL) |
| `where_fts5("id", "posts_fts", "rust")` | SQLite FTS5 search |
| `where_exists(sub)`, `where_not_exists(sub)` | `EXISTS (subquery)` |
| `where_in_sub(col, sub)`, `where_not_in_sub` | `col IN (subquery)` |
| `where_raw("price * stock > ?", vec![1000.into()])`, `or_where_raw` | raw SQL (literal strings only, values through `?`) |
| `when(cond, \|q\| ..)` | apply only if `cond` is true |
| `scope(f)` | apply a reusable function `fn published(b: Builder<Post>) -> Builder<Post>` |

### Relations in queries

| Method | Meaning |
|---|---|
| `with(&["author", "comments.author"])` | eager-load (one query per relation level, no N+1) |
| `with_where("comments", \|q\| q.where_eq("approved", true))` | eager-load with a condition |
| `with_count(&["comments"])` | adds `comments_count` |
| `with_count_where("comments", \|q\| ..)` | count with a condition |
| `with_sum("items", "price")`, `with_avg`, `with_min`, `with_max` | adds `items_sum_price`, ... |
| `with_exists(&["comments"])` | adds `comments_exists` (`true` / `false`) |
| `has(rel)`, `doesnt_have(rel)`, `where_has(rel, f)`, `or_where_has`, `where_doesnt_have` | filter by related rows |
| `without_global_scope()` | skip the model's `global_scope` |

### Order, limit, select

| Method | Meaning |
|---|---|
| `order_by(col, "asc" \| "desc")`, `order_by_desc(col)` | sort |
| `latest()` / `oldest()` | by `created_at` |
| `latest_by(col)` / `oldest_by(col)` | by another column |
| `order_by_json("meta->rank", "asc")` | by a key in a JSON column |
| `order_by_raw("...")` | raw (literal only) |
| `in_random_order()`, `random(n)` | random order, `n` random rows |
| `reorder()` | remove previous ordering |
| `sort_by(req.query_param("sort").as_deref(), &["id", "title"], ("id", "desc"))` | sort from client input: `?sort=title` or `?sort=-title`; a column not in the list answers `400` |
| `limit(n)` / `take(n)`, `offset(n)` / `skip(n)` | limit |
| `select(["id", "title"])`, `select_raw(..)` | choose columns |
| `distinct()` | `SELECT DISTINCT` |
| `join(table, a, op, b)`, `left_join` | joins (at most 16 by default, `max_joins(n)`) |
| `group_by(["status"])`, `having_raw(..)` | grouping (on raw `Query`) |
| `lock_for_update()`, `shared_lock()` | row locks, inside a transaction |
| `dump()` | print the SQL and bindings (development) |
| `to_sql()` | the SQL and bindings as values |

### Terminal methods

| Method | Returns |
|---|---|
| `get()` | `Vec<M>` |
| `first()` | `Option<M>` |
| `first_or_fail()` | `M` or `404` |
| `sole()` | exactly one: `404` if none, `400` if more than one |
| `count()`, `exists()`, `doesnt_exist()` | `u64`, `bool` |
| `sum(col)` | `f64` |
| `avg(col)` | `Option<f64>` |
| `min(col)`, `max(col)` | JSON value |
| `pluck(col)` | `Vec<Value>` |
| `pluck_keyed::<K, V>(key, val)` | `HashMap<K, V>` |
| `value(col)` | `Option<Value>` from the first row |
| `count_if(\|q\| ..)`, `sum_if(col, \|q\| ..)` | aggregate with an extra condition |
| `paginate(page, per)`, `simple_paginate`, `cursor_paginate(per, cursor)`, `cursor_paginate_desc` | pages |
| `chunk_by_id(500, \|batch\| { ..; Ok(true) })` | process in batches (return `Ok(false)` to stop) |
| `chunk_by_offset(500, f)` | the same by offset (keeps your ordering) |
| `lazy(500)` | an iterator that loads 500 rows at a time |
| `cursor(500, \|item\| { ..; Ok(true) })` | one model at a time |
| `update(&attrs)`, `increment(col, n)`, `decrement(col, n)` | write to every matching row |
| `delete()`, `force_delete()`, `prune_deleted(age)` | delete matching rows |

Every terminal method also has an `_on(ex, ..)` version (`get_on`,
`first_on`, ...) that runs on a given connection or transaction.

## Pagination

| Method | JSON (`.json_response()`) | Use when |
|---|---|---|
| `paginate(page, per_page)` | `{"data": [...], "meta": {"total", "page", "per_page", "last_page"}}` | you need page numbers |
| `simple_paginate(page, per_page)` | `{"data": [...], "meta": {"page", "per_page", "has_more"}}` | big tables (no `COUNT`) |
| `cursor_paginate(per_page, cursor)` | `{"data": [...], "meta": {"per_page", "next_cursor"}}` | infinite scroll, very big tables |

`page` starts at 1. `per_page` is limited to 1..100 (`MAX_PER_PAGE`), so a
client cannot ask for a million rows. The cursor is opaque and is checked
when decoded; a malformed cursor answers `400`.

## Relations

Defined in `relations()`:

```rust
fn relations() -> Vec<Relation> {
    vec![
        Relation::belongs_to::<User>("author", "user_id"),
        Relation::has_many::<Comment>("comments", "post_id"),
        Relation::has_one::<Cover>("cover", "post_id"),
        Relation::belongs_to_many::<Tag>("tags", "post_tag", "post_id", "tag_id")
            .with_pivot(&["position"])
            .with_timestamps(),
        Relation::morph_many::<Self, Like>("likes", "likeable"),
    ]
}
```

| Constructor | Meaning |
|---|---|
| `has_many::<R>(name, foreign_key)` | many `R` rows have `foreign_key = self.id` |
| `has_one::<R>(name, foreign_key)` | one `R` row |
| `belongs_to::<R>(name, foreign_key)` | `self.foreign_key = R.id` |
| `belongs_to_many::<R>(name, pivot, foreign_pivot_key, related_pivot_key)` | many-to-many through a pivot table |
| `has_many_through::<R>(name, through, first_key, second_key)` | `Country -> users -> posts` |
| `has_one_through::<R>(..)` | the same, one row |
| `morph_many::<P, R>(name, morph)` / `morph_one` | polymorphic children (`<morph>_type`, `<morph>_id`) |
| `morph_to(name, morph).morph_type::<A>().morph_type::<B>()` | the polymorphic parent |
| `.local_key(col)`, `.owner_key(col)` | use another key than `id` |
| `.with_pivot(&[..])`, `.with_timestamps()` | pivot columns to load / fill |

Using them:

| Call | Meaning |
|---|---|
| `post.load(&["comments"])`, `post.load_missing(&[..])` | load into the struct field |
| `Post::load_many(&mut posts, &["author"])` | load for a list (one query) |
| `post.relation_loaded("comments")` | `bool` |
| `post.related::<Comment>("comments")` | a builder for the related rows; add conditions |
| `post.attach("tags", &[1, 2])`, `attach_with("tags", &[3], &json!({"position": 1}))` | add pivot rows |
| `post.detach("tags", &[1])` | remove pivot rows |
| `post.sync("tags", &[2, 3])` | make the pivot exactly these ids; returns what was attached / detached |

How to declare relation fields in the struct is in
[chapter 24](#10-relation-fields).

## Output

| Call | Result |
|---|---|
| `post.public_json()` | JSON without `HIDDEN` columns, with loaded relations |
| `post.to_json()` | JSON with everything (do not send it to clients) |
| `post.json_response(Status::OK)` | a `Response` from `public_json()` |
| `page.json_response()` | a `200` response for a page |

## Transactions

```rust
let order = Db::transaction(|tx| {
    let order = Order::create_on(tx, &input)?;
    Product::query().where_eq("id", input.product_id).increment_on(tx, "stock", -1)?;
    SendReceipt { order_id: order.id.unwrap_or(0) }.dispatch_on(tx)?;
    Ok(order)
})?;
```

- If the closure returns `Err`, everything is rolled back,
  including the job.
- A transaction inside a transaction becomes a savepoint.
- `Db::after_commit(|| ..)` runs code only once the outermost transaction
  has committed (and never if it rolls back).
- `fornthulani_plugin_orm::in_transaction()` tells you whether you are in
  one.
- Use the `_on(tx, ..)` methods inside the closure.

## The `Db` handle

| Function | Meaning |
|---|---|
| `Db::set(conn)` | set the default connection (the app does this in `src/db.rs`) |
| `Db::add_connection("reports", conn)`, `Db::has_connection`, `Db::connection(Some("reports"))` | more databases; use with `const CONNECTION` or `.on("reports")` |
| `Db::table("posts")` | a raw `Query` (rows are JSON maps, no model) |
| `Db::select("SELECT ... WHERE id = ?", &[1.into()])` | raw read, literal SQL only |
| `Db::statement("UPDATE ...", &[..])` | raw write, literal SQL only |
| `Db::transaction(f)`, `Db::transaction_on(conn, f)` | transactions |
| `Db::after_commit(f)` | see above |
| `Db::listen(\|event\| ..)`, `Db::forget_listener(id)`, `Db::stop_listening()` | observe every query (SQL, bindings count, time) |
| `Db::on_slow_query(threshold, f)`, `Db::log_slow_queries(threshold)` | report slow queries |
| `Db::stats()`, `Db::reset_stats()` | counters: queries, failures, time, transactions, pool |
| `Db::set_statement_timeout(Some(Duration))` | abort queries that run too long (the app sets 5 s) |
| `Db::set_encryption_key(key)` | for `Cast::Encrypted` |

Raw SQL methods accept only `&'static str`, a string literal in your
code. Request data cannot become SQL even by mistake: pass values as
parameters (`?`).

## Raw `Query`

`Query::new("table")` (or `Db::table`) works on rows as JSON maps, without
a model. Useful in migrations, reports and admin scripts.

| Method | Meaning |
|---|---|
| all conditions and ordering above | the same names |
| `get()`, `first()` | `Vec<Row>` / `Option<Row>` (`Row` is a JSON map) |
| `insert(pairs)`, `insert_get_id(pairs, "id")` | insert one row (`pairs_from_json(&json!({..}))?` builds `pairs`) |
| `insert_many(&rows)`, `insert_or_ignore(&rows)`, `upsert(&rows, unique_by, update)` | bulk |
| `update(pairs)`, `delete()` | write |
| `truncate_cascade()` | PostgreSQL `TRUNCATE ... CASCADE` |
| `group_by(cols)`, `having_raw(sql, params)`, `alias(name)` | reports |

## Errors

Every database error becomes a clear HTTP answer when you use `?` in a
controller. The client never sees SQL or internal details; the full error
is in the log with the request id.

| `OrmError` | When | HTTP |
|---|---|---|
| `NotFound` | `find_or_fail`, `first_or_fail`, `sole` | `404` `{"message":"not found: posts not found"}` |
| `Invalid` | bad column name, sort not allowed, bad cursor, a value a cast refuses | `400` `{"message":"bad request: invalid query parameter"}` |
| `Constraint` | unique, foreign key or check violated | `409` `{"message":"conflict: the request conflicts with existing data"}` |
| `Rejected(msg)` | you return it from a hook or observer | `422` `{"message":"unprocessable: <your message>"}` |
| `Db` | connection lost, timeout, other database errors | `500` `{"message":"Internal Server Error"}` |
| `NoConnection` | no database configured | `500` |

Return `Err(OrmError::Rejected("paid orders cannot be deleted".into()))`
from a `deleting` hook to refuse an action with a message the client can
show.

Next: [Reference: validation](#27-reference-validation)

---

# 27. Reference: validation

Every rule, every default message, and every way to validate. The
guided introduction is [chapter 7](#7-validation).

## Three ways to validate

**1. A form request** (what the generator writes; best for create and
update):

```rust
use fornthulani_plugin_validate::{FormRequest, Rules, ValidateExt};

#[derive(Debug, Serialize, Deserialize)]
pub struct StorePost {
    pub title: String,
    pub body: String,
    pub tags: Option<Vec<String>>,
}

impl FormRequest for StorePost {
    fn rules() -> Rules {
        Rules::new()
            .field("title", "required|string|max:200")
            .field("body", "required|string")
            .field("tags", "nullable|array|max:10")
            .field("tags.*", "string|max:30")
    }

    // optional: return false to answer 403 before validating
    fn authorize(req: &fornthulani::Request) -> bool {
        req.bearer_token().is_some()
    }
}

// in the controller
let input: StorePost = req.validated()?;      // 403 / 415 / 400 / 422 handled for you
```

**2. Inline rules** (quick endpoints, rules built at runtime):

```rust
let data = req.validate([
    ("q", "required|string|min:2|max:100"),
    ("page", "nullable|integer|min:1"),
])?;
let q = data.str("q").unwrap_or_default();
let page = data.i64("page").unwrap_or(1);
```

**3. The validator on any JSON** (jobs, imports, tests):

```rust
use fornthulani_plugin_validate::Validator;

let v = Validator::make(json!({"email": "x"}), [("email", "required|email")]);
if v.fails() {
    println!("{}", v.errors().to_json());
}
let ok = v.validate();   // Result<Validated, ValidationErrors>
```

## What happens to the input

1. **Read**: query-string parameters, then the body, merged into one JSON
   object (the body wins on conflicts). The body may be JSON
   (`application/json` or any `application/*+json`) or a form
   (`application/x-www-form-urlencoded`, with `tags[]=a` and
   `user[name]=x`). Any other non-empty body is `415`; invalid JSON is
   `400 bad request: invalid json`; a JSON body that is not an object is
   `400`.
2. **Check**: every rule of every field, in order.
3. **Keep only what has rules.** Fields the client sent without a rule
   are dropped, so they can never reach your database.
4. **Coerce**: with `integer`, `"42"` becomes `42`; with `numeric`,
   `"1.5"` becomes `1.5`; with `boolean`, `"true"` / `"1"` / `1` become
   `true` and `"false"` / `"0"` / `0` become `false`. This makes HTML forms
   and query strings work with typed structs.
5. **Deserialize** into your struct (`validated::<T>()`) or give you a
   `Validated` value (`validate(..)`).

## The error response

```json
{
  "message": "The title field is required. (and 1 more error)",
  "errors": {
    "title": ["The title field is required."],
    "tags.2": ["The tags.2 field must not be greater than 30 characters."]
  }
}
```

Status `422 Unprocessable Entity`. `message` is the first error plus a
count; `errors` has every message per field, in rule order. In the
frontend: show `errors[field][0]` next to each input.

## Writing rules

- Rules are separated by `|`; arguments follow `:`, separated by `,`:
  `"required|string|between:2,50"`.
- Nested fields use dots: `"address.city"`. Every item of a list: `"tags.*"`,
  `"items.*.qty"`.
- Most rules only look at a value that is **present and not empty**. A
  missing field passes `string|max:10`; add `required` when it must be
  there.
- `nullable` lets `null` pass all other rules.
- `sometimes` skips the field entirely when it was not sent (used for
  `PATCH`).
- `bail` stops at the first failing rule of the field.
- An unknown rule name **fails** (closed by default) and logs a warning,
  so a typo never turns a check off silently.

Typed constructors, for patterns that contain `|` or `,`, or values
computed at runtime:

```rust
use fornthulani_plugin_validate::rules;

Rules::new()
    .field("code", [rules::required(), rules::regex("^(AB|CD)-[0-9]{4}$")])
    .field("role", [rules::required(), rules::one_of(["admin", "editor"])])
    .field("email", format!("required|email|unique:users,email,{id}"))
```

Constructors: `required`, `nullable`, `string`, `integer`, `numeric`,
`boolean`, `array`, `email`, `url`, `uuid`, `date`, `confirmed`,
`min(n)`, `max(n)`, `size(n)`, `between(a, b)`, `one_of(list)`,
`not_one_of(list)`, `regex(p)`, `same(field)`, `different(field)`,
`unique(table, col)`, `exists(table, col)`, and
`Rule::custom(|value| ..)` (below).

## All rules

### Presence

| Rule | Passes when |
|---|---|
| `required` | present and not empty (not `null`, `""`, whitespace, `[]`, `{}`) |
| `present` | the key exists (it may be empty) |
| `filled` | if present, it is not empty |
| `nullable` | `null` is accepted; other rules are skipped for `null` |
| `sometimes` | only validate when the key was sent |
| `prohibited` | the field is missing or empty |
| `bail` | (modifier) stop at the first failure for this field |

### Conditional presence

| Rule | Required when |
|---|---|
| `required_if:other,v1,v2` | `other` equals one of the values |
| `required_unless:other,v1,v2` | `other` equals none of the values |
| `required_with:a,b` | any of `a`, `b` is present |
| `required_with_all:a,b` | all of `a`, `b` are present |
| `required_without:a,b` | any of `a`, `b` is missing |
| `required_without_all:a,b` | all of `a`, `b` are missing |

### Types

| Rule | Passes when |
|---|---|
| `string` | a JSON string |
| `integer` | an integer, or a string of one (`"42"`) |
| `numeric` | a number, or a string of one (`"1.5"`) |
| `boolean` | `true`, `false`, `1`, `0`, `"1"`, `"0"`, `"true"`, `"false"` |
| `array` | a JSON array **or object** |
| `json` | a string that contains valid JSON |
| `accepted` | `yes`, `on`, `1`, `true` (terms of service checkboxes) |
| `declined` | `no`, `off`, `0`, `false` |

### Formats

| Rule | Passes when |
|---|---|
| `email` | a valid email address |
| `url` | an `http://` or `https://` URL with a valid host (max 2048 characters) |
| `uuid` | a UUID (`8-4-4-4-12` hex digits) |
| `ip`, `ipv4`, `ipv6` | an IP address |
| `date` | `YYYY-MM-DD`, optionally followed by a time and offset (`2026-01-15T10:30:00Z`); the day must exist (`2026-02-30` fails, `2024-02-29` passes) |

### Text

| Rule | Passes when |
|---|---|
| `alpha` | letters only (Unicode) |
| `alpha_num` | letters and digits |
| `alpha_dash` | letters, digits, `-` and `_` |
| `ascii` | ASCII characters only |
| `lowercase` / `uppercase` | the whole text is lower / upper case |
| `starts_with:a,b` / `ends_with:a,b` | starts / ends with one of the values |
| `regex:pattern` / `not_regex:pattern` | matches / does not match (linear-time engine, no ReDoS; patterns up to 2048 characters) |

### Size and comparison

`min`, `max`, `between`, `size`, `gt`, `gte`, `lt`, `lte` measure:

- **numbers** (with `integer` or `numeric` in the rules): the value,
- **strings**: the number of characters,
- **arrays**: the number of items.

| Rule | Passes when |
|---|---|
| `min:n` | at least `n` |
| `max:n` | at most `n` |
| `between:a,b` | from `a` to `b` |
| `size:n` | exactly `n` |
| `gt:n`, `gte:n`, `lt:n`, `lte:n` | greater than, at least, less than, at most `n` |
| `digits:n` | a string of exactly `n` digits |
| `digits_between:a,b` | a string of `a` to `b` digits |

### Lists and other fields

| Rule | Passes when |
|---|---|
| `in:a,b,c` | one of the values |
| `not_in:a,b,c` | none of the values |
| `same:other` | equal to the field `other` |
| `different:other` | different from the field `other` |
| `confirmed` | equal to `<field>_confirmation` (`password` and `password_confirmation`) |
| `distinct` | on `list.*`: no two items are equal |

### Dates

| Rule | Passes when |
|---|---|
| `after:2026-01-01` | a later date |
| `after:starts_on` | later than the field `starts_on` |
| `after_or_equal:x`, `before:x`, `before_or_equal:x` | the same comparisons |

The argument is a date or the name of another field. For "after today",
build the rule at runtime:
`format!("required|date|after:{}", &fornthulani_plugin_orm::now_iso()[..10])`.

### Database (ORM feature `validation`, enabled in generated apps)

| Rule | Passes when |
|---|---|
| `unique:users,email` | no row in `users` has this `email` |
| `unique:users,email,{id}` | the same, ignoring the row with this id (updates) |
| `unique:users,email,NULL,id,deleted_at,NULL` | ignore soft-deleted rows |
| `exists:projects,id` | a row in `projects` has this `id` |
| `exists:roles,id,active,true` | ... and `active = true` |
| `exists:tags,id` on a list | every item exists |

Full syntax:
`unique:[connection.]table[,column[,ignore[,id_column[,where_col,where_val]...]]]`
and `exists:[connection.]table[,column[,where_col,where_val]...]`.
`column` defaults to the field name. In the extra `where` pairs, `NULL`
means `IS NULL`, `NOT_NULL` means `IS NOT NULL` and `!x` means `!= x`.

Both rules go through the query builder (bound values, checked names) and
fail closed: a missing table or a database error reports the value as
invalid. The database unique index is still the final guarantee, because
two requests can pass `unique` at the same moment; the second insert then
answers `409`.

## Default messages

`:attribute` is the field name with `_` replaced by spaces (`due_on` →
`due on`), or the label you set with `.attribute(..)`.

| Rule | Message |
|---|---|
| `required` | The :attribute field is required. |
| `present` | The :attribute field must be present. |
| `filled` | The :attribute field must have a value. |
| `prohibited` | The :attribute field is prohibited. |
| `required_if` | The :attribute field is required when :other is :value. |
| `required_unless` | The :attribute field is required unless :other is in :values. |
| `required_with`, `required_with_all` | The :attribute field is required when :values is present. |
| `required_without`, `required_without_all` | The :attribute field is required when :values is not present. |
| `accepted` | The :attribute field must be accepted. |
| `declined` | The :attribute field must be declined. |
| `string` | The :attribute field must be a string. |
| `integer` | The :attribute field must be an integer. |
| `numeric` | The :attribute field must be a number. |
| `boolean` | The :attribute field must be true or false. |
| `array` | The :attribute field must be an array. |
| `json` | The :attribute field must be a valid JSON string. |
| `email` | The :attribute field must be a valid email address. |
| `url` | The :attribute field must be a valid URL. |
| `uuid` | The :attribute field must be a valid UUID. |
| `ip` / `ipv4` / `ipv6` | The :attribute field must be a valid IP / IPv4 / IPv6 address. |
| `date` | The :attribute field must be a valid date. |
| `alpha` | The :attribute field must only contain letters. |
| `alpha_num` | The :attribute field must only contain letters and numbers. |
| `alpha_dash` | The :attribute field must only contain letters, numbers, dashes, and underscores. |
| `ascii` | The :attribute field must only contain single-byte alphanumeric characters and symbols. |
| `lowercase` / `uppercase` | The :attribute field must be lowercase / uppercase. |
| `regex`, `not_regex` | The :attribute field format is invalid. |
| `in`, `not_in` | The selected :attribute is invalid. |
| `same` | The :attribute field must match :other. |
| `different` | The :attribute field and :other must be different. |
| `confirmed` | The :attribute field confirmation does not match. |
| `digits` | The :attribute field must be :digits digits. |
| `digits_between` | The :attribute field must be between :min and :max digits. |
| `starts_with` | The :attribute field must start with one of the following: :values. |
| `ends_with` | The :attribute field must end with one of the following: :values. |
| `distinct` | The :attribute field has a duplicate value. |
| `min` | ... must be at least :min. / at least :min characters. / have at least :min items. |
| `max` | ... must not be greater than :max. / :max characters. / must not have more than :max items. |
| `between` | ... must be between :min and :max. / :min and :max characters. / have between :min and :max items. |
| `size` | ... must be :size. / :size characters. / contain :size items. |
| `gt`, `gte`, `lt`, `lte` | ... must be greater than / greater than or equal to / less than / less than or equal to :value (characters, items). |
| `after`, `after_or_equal`, `before`, `before_or_equal` | The :attribute field must be a date after / after or equal to / before / before or equal to :date. |
| `unique` | The :attribute has already been taken. |
| `exists` | The selected :attribute is invalid. |
| unknown rule | The :attribute field uses an undefined rule (name). |

## Custom messages and labels

```rust
Rules::new()
    .field("email", "required|email")
    .field("dob", "required|date|before:2010-01-01")
    .message("required", "Please fill in :attribute.")          // every field
    .message("dob.before", "You must be at least 16.")          // one field, one rule
    .attribute("dob", "date of birth")                          // label in messages
```

Placeholders: `:attribute`, `:min`, `:max`, `:size`, `:value`, `:values`,
`:other`, `:date`, `:digits`.

To translate the API, set your own message for every rule you use (for
example in a shared `fn rules_de() -> Rules`).

## Custom rules

For one field:

```rust
use fornthulani_plugin_validate::Rule;

.field("sku", [
    rules::required(),
    Rule::custom(|v| match v.as_str() {
        Some(s) if s.starts_with("ACME-") => Ok(()),
        _ => Err("The :attribute must start with ACME-.".into()),
    }),
])
```

For the whole app, usable in rule strings (`"required|vat_id"`):

```rust
use fornthulani_plugin_validate::{ExtCtx, extend};

fn vat_id(ctx: &ExtCtx<'_>) -> bool {
    ctx.value.as_str().is_some_and(|s| s.len() >= 8 && s[..2].chars().all(|c| c.is_ascii_uppercase()))
}

// once at startup, e.g. in src/app.rs
extend("vat_id", vat_id, "The :attribute is not a valid VAT number.");
```

`ExtCtx` gives you `value`, `args` (the values after `:`), `attribute`
(the field path) and the whole `input`.

## The `Validated` value

What `req.validate(..)` returns:

| Method | Returns |
|---|---|
| `get("a.b")` | `Option<&Value>` |
| `str("email")` | `Option<&str>` |
| `i64("age")`, `f64("price")`, `bool("active")` | typed values |
| `deserialize::<T>()` | your struct |
| `as_value()`, `into_value()` | the JSON |

## `ValidationErrors`

What `Validator::validate()` returns on failure:

| Method | Returns |
|---|---|
| `get("email")` | `Option<&[String]>` |
| `has("email")` | `bool` |
| `first()` | the first message |
| `count()`, `is_empty()`, `fields()` | counts and field names |
| `to_json()` | the 422 body shown above |
| `into_response()` | the `422` response |

Using `?` on it in a controller sends the `422` response.

Next: [Reference: HTTP](#28-reference-http-requests-responses-routing-server)

---

# 28. Reference: HTTP (requests, responses, routing, server)

The `fornthulani` core crate: everything between the network and your
controller. Guided introductions: [routing](#5-routing) and
[controllers](#6-controllers-requests-and-responses).

```rust
use fornthulani::{Middleware, Params, Request, Resource, Response, Router, Server, ServerConfig, Status, ThulaniError};
```

## Controllers

A controller is a plain function:

```rust
pub fn show(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let id: i64 = params.parse("id")?;
    let post = Post::find_or_fail(id)?;
    Ok(post.json_response(Status::OK))
}
```

The type is `fornthulani::Controller`
(`fn(&Request, &Params) -> Result<Response, ThulaniError>`). Any error
returned with `?` becomes the right HTTP answer (table at the end).

## `Request`

| Field / method | Meaning |
|---|---|
| `req.method` | `"GET"`, `"POST"`, ... |
| `req.path` | canonical, percent-decoded path (`/posts/1`) |
| `req.query_string` | the raw query string, without `?` |
| `req.headers` | a map with **lower-case** names |
| `req.body` | the raw body bytes |
| `req.remote_addr` | `Option<SocketAddr>` of the client (the proxy's, behind a proxy) |
| `req.id` | the request id (from a well-formed `X-Request-Id`, or generated); echoed in the response and in the log |
| `req.extensions` | typed storage that middleware fills for controllers (`insert`, `get::<T>()`) |
| `req.header("Authorization")` | `Option<&str>`, case-insensitive |
| `req.content_type()` | the raw `Content-Type` |
| `req.media_type()` | `Content-Type` lower-cased without parameters (`application/json`) |
| `req.bearer_token()` | the token from `Authorization: Bearer ...` |
| `req.query()` | decoded query parameters, `Vec<(String, String)>` in order |
| `req.query_param("page")` | one decoded parameter, `Option<String>` |
| `Request::new("GET", "/posts?page=2")` | build a request by hand (tests) |

From the plugins (imported traits):

| Method | Plugin | Meaning |
|---|---|---|
| `req.input()` | validate (`ValidateExt`) | query + body merged into one JSON object |
| `req.validate(rules)`, `req.validated::<T>()` | validate | [chapter 27](#27-reference-validation) |
| `req.json::<T>()`, `req.is_json()` | json-body (`JsonBody`) | parse the JSON body without rules |
| `req.msgpack::<T>()` | msgpack-body (`MsgPackBody`) | parse a MessagePack body |
| `req.claims::<T>()`, `req.jwt()`, `req.provided::<T>()` | auth | [chapter 29](#29-reference-authentication-and-security) |

The parser is strict on purpose (this is what stops request smuggling
behind a proxy): CRLF line endings only, one `Content-Length` and never
together with `Transfer-Encoding` (chunked uploads answer `501`), exactly
one `Host`, no control characters in headers, and the path is
canonicalised once: `..`, `.`, encoded slashes and control characters are
refused with `400`.

## `Response`

| Constructor | Result |
|---|---|
| `Response::json(Status::OK, &value)` | JSON from anything `Serialize` |
| `Response::json_message(Status::ACCEPTED, "queued")` | `{"message": "queued"}` |
| `Response::empty(Status::NO_CONTENT)` | no body |
| `Response::text(Status::OK, "pong")` | plain text |
| `Response::msgpack(Status::OK, &value)` | MessagePack |
| `Response::new(status, "text/csv", bytes)` | any content type |
| `.header("Cache-Control", "max-age=60")` | add a header (chainable) |
| `.get_header("content-type")` | read a header |
| `model.json_response(Status::CREATED)`, `page.json_response()` | from the ORM |

Control characters (line breaks included) are removed from header values,
and invalid header names are dropped, so a header can never be split into
two (response splitting). `Content-Length`, `Connection` and the other
framing headers are written only by the framework.

### Files

```rust
use fornthulani::{Body, FileStream};

pub fn download(_: &Request, params: &Params) -> Result<Body, ThulaniError> {
    let name = params.require("name")?;
    let file = FileStream::open_within("storage/exports", name)
        .map_err(|_| ThulaniError::NotFound("file not found".into()))?;
    Ok(Body::Stream(file))
}

router.stream_get("/exports/:name", download).with(auth::required());
```

`open_within` refuses anything that leaves the folder (`..`, absolute
paths, symlinks pointing outside). Never pass user input to
`FileStream::open`. Files are streamed, not loaded into memory.

## `Status`

| Constant | Code | Typical use |
|---|---|---|
| `OK` | 200 | read, update |
| `CREATED` | 201 | `POST` that created something |
| `ACCEPTED` | 202 | queued for later |
| `NO_CONTENT` | 204 | `DELETE` |
| `BAD_REQUEST` | 400 | malformed input |
| `UNAUTHORIZED` | 401 | no or bad token |
| `FORBIDDEN` | 403 | not allowed |
| `NOT_FOUND` | 404 | |
| `METHOD_NOT_ALLOWED` | 405 | |
| `REQUEST_TIMEOUT` | 408 | client too slow |
| `CONFLICT` | 409 | unique / foreign key conflict |
| `PAYLOAD_TOO_LARGE` | 413 | body over the limit |
| `URI_TOO_LONG` | 414 | |
| `UNSUPPORTED_MEDIA_TYPE` | 415 | wrong `Content-Type` |
| `EXPECTATION_FAILED` | 417 | |
| `UNPROCESSABLE_ENTITY` | 422 | validation failed |
| `TOO_MANY_REQUESTS` | 429 | rate limit |
| `REQUEST_HEADER_FIELDS_TOO_LARGE` | 431 | |
| `INTERNAL_SERVER_ERROR` | 500 | |
| `NOT_IMPLEMENTED` | 501 | |
| `SERVICE_UNAVAILABLE` | 503 | too many connections |
| `HTTP_VERSION_NOT_SUPPORTED` | 505 | |

Methods: `code()`, `reason()`, `is_error()`, `is_server_error()`.

## Errors: `ThulaniError`

Return any of these from a controller or middleware. In the generated
app (`api_only`), every error body is JSON: `{"message": "..."}`.

| Variant | Status | Body |
|---|---|---|
| `BadRequest(msg)` | 400 | `bad request: msg` |
| `Unauthorized(msg)` | 401 | `unauthorized: msg` |
| `Forbidden(msg)` | 403 | `forbidden: msg` |
| `NotFound(msg)` | 404 | `not found: msg` |
| `MethodNotAllowed(msg)` | 405 | `method not allowed: msg` |
| `Conflict(msg)` | 409 | `conflict: msg` |
| `PayloadTooLarge(msg)` | 413 | `payload too large: msg` |
| `UnsupportedMediaType(msg)` | 415 | `unsupported media type: msg` |
| `Unprocessable(msg)` | 422 | `unprocessable: msg` |
| `TooManyRequests(msg)` | 429 | `too many requests: msg` |
| `Internal(msg)` | 500 | `Internal Server Error` (msg is **only logged**) |
| `Io(err)` | 500 | `Internal Server Error` (only logged) |
| `Response(Box<Response>)` | any | a full response you built (validation uses this for its 422) |

Converted automatically with `?`: `OrmError` (404 / 400 / 409 / 422 /
500, see [chapter 26](#errors)),
`ValidationErrors` (422), policy denials (403 / 404), `JobError` in
dispatch (500), `std::io::Error` (500).

Real answers from a running app:

```text
404  {"message":"not found: tasks not found"}
404  {"message":"Not Found"}                                   (no route)
405  {"message":"method DELETE not allowed on /hello"}
400  {"message":"bad request: invalid `id`"}                   (/tasks/abc)
400  {"message":"bad request: invalid json"}
415  {"message":"unsupported media type: expected application/json or application/x-www-form-urlencoded"}
401  {"message":"missing bearer token"}
401  {"message":"unauthorized: invalid credentials"}
403  {"message":"forbidden: This action is unauthorized."}
429  {"message":"Too Many Requests"}                           (+ Retry-After)
```

## `Router`

```rust
let mut router = Router::new();

router.get("/posts", post::index).name("posts.index");
router.get("/posts/:id", post::show).name("posts.show");
router.post("/posts", post::store).with(auth::required()).name("posts.store");
router.put("/posts/:id", post::update).with(auth::required());
router.patch("/posts/:id", post::update).with(auth::required());
router.delete("/posts/:id", post::destroy).with(auth::required());
```

| Method | Meaning |
|---|---|
| `get`, `post`, `put`, `patch`, `delete` | register a route; returns a `Route` |
| `stream_get(path, f)` | a `GET` route that returns a `Body` (files) |
| `resource("/posts", Resource::new().index(..).show(..).store(..).update(..).destroy(..))` | the five REST routes at once (`update` registers `PUT` and `PATCH`) |
| `group("/api/v1", \|r\| { r.get(..); })` | a prefix for many routes; groups can be nested |
| `path_for("posts.show")` | the pattern of a named route (`/posts/:id`) |
| `dispatch(&mut req)` | run a request through the router (tests) |

On a `Route`:

| Method | Meaning |
|---|---|
| `.name("posts.show")` | name the route |
| `.with(middleware)` | middleware for this route only; can be chained |

Paths:

- `:name` is a parameter (`/users/:user_id/posts/:id`); it matches one
  segment.
- Matching is exact and case-sensitive. `/posts/` and `/posts` are the
  same (the trailing slash is removed when the path is canonicalised).
- A path that exists with another method answers `405`, otherwise `404`.

## `Params`

| Method | Returns |
|---|---|
| `params.get("id")` | `Option<&str>` |
| `params.require("id")` | `&str` (500 if the route has no such parameter: a bug in your routes) |
| `params.parse::<i64>("id")` | the value parsed with `FromStr`; `400 invalid `id`` if it does not parse (the value is not echoed) |

## Middleware

```rust
use fornthulani::{Middleware, Request, Response, ThulaniError};

pub struct RequireJson;

impl Middleware for RequireJson {
    /// Before the controller. Ok(None) = continue, Ok(Some(resp)) = answer now, Err = reject.
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        if !req.body.is_empty() && req.media_type().as_deref() != Some("application/json") {
            return Err(ThulaniError::UnsupportedMediaType("send JSON".into()));
        }
        Ok(None)
    }

    /// After the controller, in reverse order. Can change the response.
    fn after(&self, _req: &Request, resp: &mut Response) {
        resp.extra_headers.push(("X-Api-Version".into(), "1".into()));
    }
}

// for every route:
let server = server.with_middleware(RequireJson);
// for one route:
router.post("/import", import::run).with(RequireJson);
```

Order: global middleware run first (in the order added), then route
middleware, then the controller; `after` runs in reverse. Middleware can
pass data to controllers with `req.extensions.insert(value)`.

Middleware that come with fornthulani: `JwtAuth`, `ApiKeyAuth`,
`RateLimit`, `Csrf`, `SessionLayer`, `Provide` (auth plugin), `Cors`
(cors plugin), the request logger (log plugin), `Can` (policy plugin).

## `Server`

```rust
let server = Server::with_config(router, ServerConfig::production())
    .with_app_config(cfg.clone())          // your config, readable by plugins
    .with_middleware(RateLimit::per_minute(300));
server.run_blocking("0.0.0.0:8080")?;
```

| Method | Meaning |
|---|---|
| `Server::new(router)` | development defaults |
| `Server::with_config(router, config)` | explicit limits |
| `Server::api(router)` | `ServerConfig::production()` (JSON errors, API headers) |
| `.configure(config)` | replace the config |
| `.with_app_config(value)`, `.app_config::<T>()` | store / read your own config |
| `.with_middleware(mw)` | global middleware |
| `.run_blocking(addr)` | serve until the process stops |
| `.spawn(addr)` | serve in a thread; returns `(ServerHandle, JoinHandle)`; `handle.shutdown()` stops accepting and lets running requests finish (up to 30 s) |

The generated app always uses `api_only(true)`, in development too, so
you see the same JSON errors and headers you will have in production.

## `ServerConfig`

| Field (builder method) | Default | When exceeded |
|---|---|---|
| `max_request_line` | 8 KiB | 414 |
| `max_header_bytes` | 16 KiB | 431 |
| `max_headers` | 64 | 431 |
| `max_body_bytes` (`.max_body_bytes(n)`) | 1 MiB | 413, checked **before** reading the body |
| `header_timeout` (`.header_timeout(d)`) | 10 s | 408 (stops slowloris) |
| `body_timeout` (`.body_timeout(d)`) | 30 s | 408 |
| `write_timeout` (`.write_timeout(d)`) | 30 s | connection closed |
| `max_connections` (`.max_connections(n)`) | 1024 | fast 503 |
| `api_only` (`.api_only(bool)`) | `false` (`production()`: `true`) | JSON errors, API headers |
| `security_headers` (`.security_headers(bool)`) | `true` | |

In the generated app, `[server] max_body_bytes` in `fornthulani.toml`
sets the body limit.

## Security headers

Added to every response (a header your controller sets is never
overwritten):

| Header | Value |
|---|---|
| `X-Content-Type-Options` | `nosniff` |
| `Referrer-Policy` | `no-referrer` |
| `X-Frame-Options` | `DENY` |
| `Cross-Origin-Resource-Policy` | `same-origin` |
| `X-Request-Id` | the request id |
| `Cache-Control` (api_only) | `no-store` |
| `Content-Security-Policy` (api_only) | `default-src 'none'; frame-ancestors 'none'` |
| `RateLimit-Limit`, `RateLimit-Remaining`, `RateLimit-Reset` | with the rate limiter |

`Strict-Transport-Security` (HSTS) belongs on the HTTPS proxy in front of
the app (Caddy, nginx); see [chapter 18](#18-deployment).

## CORS (cors plugin)

Set in `fornthulani.toml`, applied by `src/plugins/cors.rs`:

| `[cors] allowed_origins` | Behaviour |
|---|---|
| `[]` (default) | CORS off: browsers on other origins cannot call the API (server-to-server and mobile still work) |
| `["https://app.example.com"]` | `Cors::restricted(..)`: only these origins; others get `403`; credentials allowed with `.allow_credentials()` |
| `["*"]` | `Cors::permissive()`: any origin, never with credentials |

Allowed request headers: `Content-Type`, `Authorization`. Exposed:
`Content-Type`, `Content-Length`, `Content-Disposition`, `X-Request-Id`.
Preflight answers are cached for one day (`max-age 86400`).

Next: [Reference: authentication and security](#29-reference-authentication-and-security)

---

# 29. Reference: authentication and security

The auth plugin (`fornthulani-plugin-auth`). Guided introductions:
[authentication](#10-authentication) and [security](#12-security).

```rust
use fornthulani_plugin_auth::prelude::*;
// prelude: ApiKeyAuth, ApiKeys, AuthRequestExt, Claims, Csrf, Jwt, JwtAuth,
//          MemoryStore, NoClaims, PasswordHasher, Provide, RateLimit,
//          RateLimiter, Session, SessionLayer, SessionStore (SqliteStore with `sqlite`)
```

## What a new app already has

`src/plugins/auth.rs` (generated) wires everything from `[auth]` and
`JWT_SECRET`:

| What | Where | Behaviour |
|---|---|---|
| Global rate limit | `RateLimit::per_minute(rate_per_minute)` | 300 requests / minute / client IP |
| Login and register limit | `.with(RateLimit::per_minute(login_rate_per_minute))` in `routes/auth.rs` | 5 / minute / IP; the 6th answers `429` with `Retry-After` |
| Password hashing | `Provide(PasswordHasher::new())` | Argon2id, read with `req.provided::<PasswordHasher>()?` |
| Token signer | `Provide(jwt)` | read with `req.jwt()?` |
| `auth::jwt()` | | the app's `Jwt` (issuer, audience, ttl from `[auth]`) |
| `auth::required()` | route middleware | `401` without a valid bearer token |
| `auth::user(req)` | in a controller | the signed-in `User` (`401` if the user was deleted) |
| `POST /login`, `POST /register`, `GET /me` | `controllers/auth.rs` | |

The generated login (constant time whether the email exists or not):

```rust
pub fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: LoginInput = req.validated()?;
    let hasher = req.provided::<PasswordHasher>()?;
    let user = User::query().where_eq("email", input.email.clone()).first()?;

    let ok = match &user {
        Some(u) => hasher.verify(&input.password, &u.password_hash),
        None => hasher.verify_dummy(&input.password), // same cost: no user enumeration
    };
    let user = user
        .filter(|_| ok)
        .ok_or_else(|| ThulaniError::Unauthorized("invalid credentials".into()))?;

    let token = req.jwt()?.issue(&user.id.unwrap_or(0).to_string(), NoClaims {})?;
    Ok(Response::json(Status::OK, &json!({
        "token": token, "token_type": "Bearer",
        "expires_in": crate::config::get().auth.token_ttl_secs,
    })))
}
```

## JWT

### `Jwt`

| Method | Default | Meaning |
|---|---|---|
| `Jwt::new(secret)` | | HS256; **fails if the secret is shorter than 32 bytes** |
| `.issuer("app")` | none | stamped on tokens and required on verify |
| `.audience("app-api")` | none | same, for `aud` |
| `.ttl(Duration)` | 15 min | lifetime of `issue` tokens |
| `.leeway(Duration)` | 30 s (max 5 min) | clock skew allowed for `exp`, `nbf`, `iat` |
| `.previous_key(old_secret)?` | | also accept tokens of the old secret (key rotation) |
| `.issue(subject, data)?` | | a token with `sub`, `exp`, `iat`, `nbf`, a fresh `jti`, plus your data |
| `.encode(&claims)?` | | sign claims you built yourself |
| `.decode::<T>(token)` | | verify; `Result<Claims<T>, JwtError>` |

Only `HS256` is accepted. `alg: none`, other algorithms, `crit` headers,
a bad signature, an expired or not-yet-valid token, a token issued in the
future and a wrong issuer or audience are all refused with `401`
(`JwtError`: `Malformed`, `UnsupportedAlgorithm`, `BadSignature`,
`Expired`, `NotYetValid`, `IssuedInFuture`, `WrongIssuer`,
`WrongAudience`, `InvalidClaims`).

### Claims with your own data

```rust
#[derive(Clone, Serialize, Deserialize)]
pub struct Role { pub role: String }

// issue
let token = req.jwt()?.issue(&user_id.to_string(), Role { role: "admin".into() })?;

// protect
router.get("/admin/stats", admin::stats).with(JwtAuth::<Role>::new(auth::jwt()));

// read
let claims = req.claims::<Role>()?;   // Claims<Role>
if claims.data.role != "admin" { return Err(ThulaniError::Forbidden("admins only".into())); }
let sub = claims.sub.as_deref();      // the user id as a string
```

`Claims<T>` fields: `sub`, `iss`, `aud`, `exp`, `nbf`, `iat`, `jti`
(all `Option` except `exp: u64`) and `data: T` (flattened into the token).
Use `NoClaims` when you only need the subject.

Keep claims small and never put secrets in them: a JWT is signed, not
encrypted, so anyone holding it can read it. For roles that change often,
prefer reading them from the database through `auth::user(req)` and a
[policy](#31-reference-policies-and-observers).

### `JwtAuth`

| Constructor | Without token | With a bad token |
|---|---|---|
| `JwtAuth::<T>::new(jwt)` | `401 missing bearer token` | `401` |
| `JwtAuth::<T>::optional(jwt)` | continues; `req.claims::<T>()` is `401` | `401` |

401 answers carry `WWW-Authenticate: Bearer`.

### Request accessors (`AuthRequestExt`)

| Method | Needs | Missing middleware |
|---|---|---|
| `req.claims::<T>()` | `JwtAuth<T>` | 401 on optional routes |
| `req.jwt()` | `JwtAuth` or `Provide(jwt)` | 500 (server bug) |
| `req.provided::<T>()` | `Provide(value)` | 500 |
| `req.api_key_id()` | `ApiKeyAuth` | 500 |
| `req.session()` | `SessionLayer` | 500 |
| `req.csrf_token()` | `Csrf` | 500 |

`Provide(value)` is a middleware that attaches any shared value (a
client, a hasher, a config) to every request.

## Passwords

| Item | Meaning |
|---|---|
| `PasswordHasher::new()` | Argon2id, 19 MiB memory, 2 iterations, parallelism 1 (OWASP) |
| `PasswordHasher::with_params(memory_kib, iterations, parallelism)?` | refuses values under the OWASP minimum (7 MiB, t >= 1) |
| `.max_concurrent(n)` | at most `n` hashes at the same time (default: number of CPUs), so a login flood cannot use all memory |
| `.hash(password)?` | a PHC string (`$argon2id$v=19$...`) with a random salt |
| `.verify(password, phc)` | `bool`, constant time |
| `.verify_dummy(password)` | same cost as `verify`, for unknown users |
| `.needs_rehash(phc)` | `true` if the hash used weaker parameters: rehash after a successful login |
| `hash_password`, `verify_password`, `verify_dummy`, `needs_rehash` | the same as free functions with default parameters |

Store hashes in a column of type `hashed` (see
[chapter 24](#24-model-field-types)); they are never serialised to JSON.

## API keys (service to service)

```rust
// once, in a terminal or a seeder: show the key, store only the digest
let key = ApiKeys::generate("svc");          // svc_<43 random chars>
let digest = ApiKeys::digest(&key);          // SHA-256 hex

// at startup
let keys = ApiKeys::new()
    .with_hash("billing", &digest)           // from the database or env
    .with_key("reports", &cfg.auth.api_key); // or a raw key from .env

router.group("/internal", |r| {
    r.post("/invoices", internal::invoice).with(ApiKeyAuth::new(keys.clone()));
});

// in the controller
let caller = req.api_key_id()?;              // "billing"
```

| Method | Meaning |
|---|---|
| `ApiKeyAuth::new(keys)` | reads `X-API-Key`; `401` without a valid key |
| `.header("X-Service-Key")` | another header |
| `.allow_bearer(true)` | also accept `Authorization: Bearer <key>` |
| `ApiKeys::verify(presented)` | `Option<&str>` (the key id), constant time |
| `secret_eq(a, b)` | constant-time compare for one-off secrets (webhook tokens) |

## Rate limiting

```rust
server.with_middleware(RateLimit::per_minute(300));                 // global
router.post("/login", auth::login).with(RateLimit::per_minute(5));  // one route, own counter
```

| Method | Meaning |
|---|---|
| `RateLimit::per_second(n)`, `per_minute(n)`, `per_hour(n)`, `new(n, window)` | sliding window per client IP |
| `.max_clients(n)` | memory bound (default 100 000 tracked clients; when full, new clients are refused rather than growing memory) |
| `.client_ip(ClientIp::new().trust_proxy(ip))` | read `X-Forwarded-For` **only** when the connection comes from this proxy |
| `.headers(false)` | do not send `RateLimit-*` headers |
| `RateLimiter::new(n, window)` with `.check(&key)` and `.reset(&key)` | the same limiter for your own keys (per user, per email) |

IPv6 clients are grouped by /64 and IPv4-mapped addresses are folded to
IPv4, so the limit cannot be bypassed by rotating addresses. Behind a
proxy, always configure `trust_proxy`, otherwise every client shares the
proxy's address.

## Cookies, sessions and CSRF (only for cookie-based browser apps)

A bearer-token API (the default) needs none of this. Use it only if a
browser frontend authenticates with cookies.

| Item | Defaults |
|---|---|
| `SessionLayer::new(MemoryStore::new())` or `SqliteStore::open("sessions.db")?` | cookie `__Host-sid`, `Secure`, `HttpOnly`, `SameSite=Lax`, idle timeout 2 h, absolute timeout 7 days |
| `.secure(false)` | plain-HTTP development only (cookie name becomes `sid`) |
| `.cookie_name`, `.same_site`, `.idle_timeout`, `.absolute_timeout` | |
| `req.session()?` with `get`, `insert`, `remove`, `contains`, `clear`, `regenerate`, `destroy`, `id`, `is_new` | call `regenerate()` after login (stops session fixation) |
| `Csrf::new(secret)?` | needs 32+ bytes; cookie `__Host-csrf`, header `X-CSRF-Token`, form field `_csrf`, cross-site requests blocked |
| `.exempt("/api")` | no CSRF on bearer-token or API-key routes |
| `cookie(req, "name")`, `cookie_values`, `SetCookie::new(..).apply(&mut resp)` | low-level cookies |
| `random_token()`, `ct_eq(a, b)` | 256-bit URL-safe token, constant-time compare |

Register `SessionLayer` before `Csrf`.

## Security checklist

What fornthulani does for you, and what you still decide.

Done by default:

- Strict HTTP parser, size limits and timeouts
  ([chapter 28](#serverconfig)).
- JSON errors that never leak internals (500s are only logged).
- Security headers on every response.
- SQL always parameterised; identifiers validated.
- Mass assignment limited to `FILLABLE`.
- `hashed` and `encrypted` columns hidden from JSON.
- Argon2id passwords.
- HS256 JWTs with a 32-byte minimum secret.
- Rate limits on everything and stricter limits on login.
- Secrets in `.env` (file permissions restricted), redacted in `Debug`.
- Destructive migrations refused in production without `--force`.
- Policies deny by default.

Your decisions:

1. Generate real secrets: `openssl rand -base64 32` for `JWT_SECRET`,
   `CSRF_SECRET` and `API_KEY`. Never commit `.env`.
2. Run behind HTTPS (Caddy or nginx) with HSTS
   ([chapter 18](#18-deployment)). Set `APP_ENV=production`.
3. Configure `trust_proxy` for the proxy address.
4. Put `.with(auth::required())` and a policy on every route that is not
   public. `--owned` resources do this for you.
5. Keep `[cors] allowed_origins` to your real frontend origins.
6. Use a database user with only the rights the app needs, and no
   password inside `DATABASE_URL` in `fornthulani.toml` (use the
   environment).
7. Rotate `JWT_SECRET` with `.previous_key(old)` instead of logging
   everybody out.

Next: [Reference: jobs, queues and scheduling](#30-reference-jobs-queues-and-scheduling)

---

# 30. Reference: jobs, queues and scheduling

The jobs plugin (`fornthulani-plugin-jobs`). Jobs are stored in your own
database (tables `jobs` and `job_batches`, created by the first
migration), so there is no Redis or broker to run. Guided introduction:
[jobs and queues](#14-jobs-queues-and-scheduling).

```rust
use fornthulani_plugin_jobs::{self as jobs, Backoff, Batch, Chain, Job, JobContext, JobError, Schedule};
```

## Writing a job

```bash
fornthulani g job SendInvoice      # src/jobs/send_invoice.rs + registration in src/jobs/mod.rs
```

```rust
#[derive(Debug, Serialize, Deserialize)]
pub struct SendInvoice {
    pub order_id: i64,            // keep payloads small: ids, never whole models or secrets
}

impl Job for SendInvoice {
    const NAME: &'static str = "send_invoice";   // stored in the table: never rename while queued
    const QUEUE: &'static str = "mail";
    const MAX_ATTEMPTS: u32 = 5;

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        let order = Order::find_or_fail(self.order_id)?;          // database error -> retried
        mailer::send(&order).map_err(JobError::retry)?;           // temporary -> retried
        if order.email.is_empty() {
            return Err(JobError::permanent("order has no email"));  // give up now
        }
        Ok(())
    }
}
```

Every job type must be registered at startup, in `src/jobs/mod.rs`
(`g job` does it):

```rust
pub fn boot(cfg: &crate::config::Config) {
    jobs::configure(cfg.jobs.clone());
    jobs::register::<send_invoice::SendInvoice>();
}
```

A worker that receives an unregistered name fails the job with "no
handler registered".

## Dispatching

```rust
SendInvoice { order_id: 7 }.dispatch()?;                     // returns the job id

SendInvoice { order_id: 7 }
    .pending()
    .on_queue("priority-mail")
    .delay(600)                // seconds from now (or .at(unix_secs))
    .priority(-10)             // lower runs first
    .max_attempts(10)
    .timeout(120)
    .unique("invoice:7")       // at most one pending job with this key
    .dispatch()?;

// inside a database transaction: the job exists only if the transaction commits
Db::transaction(|tx| {
    let order = Order::create_on(tx, &input)?;
    SendInvoice { order_id: order.id.unwrap() }.dispatch_on(tx)?;
    Ok(())
})?;
```

Use `dispatch_on(tx)` whenever the job depends on data written in the
same transaction; otherwise a worker could pick the job before the data
exists, or run it for data that was rolled back.

### `PendingDispatch` methods

| Method | Meaning |
|---|---|
| `.on_queue(name)` | override `QUEUE` |
| `.delay(secs)`, `.at(unix_secs)` | run later |
| `.priority(p)` | override `PRIORITY` (lower first) |
| `.max_attempts(n)`, `.timeout(secs)` | override the constants |
| `.unique(key)` | unique key for this dispatch |
| `.unique_for(secs)` | hold the key for N seconds (0 = until the job finishes) |
| `.unique_replace()` | a new dispatch replaces the pending job's payload and time |
| `.unique_per_queue()` | the key is unique per queue instead of globally |
| `.dispatch()`, `.dispatch_on(executor)` | queue it; returns the id |

## The `Job` trait

| Constant | Default | Meaning |
|---|---|---|
| `NAME` | required | stable name stored with the job |
| `QUEUE` | `""` = `default_queue` | queue name |
| `MAX_ATTEMPTS` | `0` = `default_max_attempts` (3) | total runs including the first |
| `TIMEOUT_SECS` | `0` = `default_timeout_secs` (60) | after this, the run is abandoned |
| `PRIORITY` | `0` | lower runs first |
| `TRANSACTION` | `false` | run inside a transaction; use `ctx.db()` for writes; rolled back on error or panic |
| `UNIQUE_FOR_SECS` | `0` | how long the unique key is held (0 = until finished) |
| `UNIQUE_MODE` | `UniqueMode::Ignore` | `Ignore` keeps the existing job (the new dispatch returns its id); `Replace` overwrites it |
| `UNIQUE_SCOPE` | `UniqueScope::Global` | or `PerQueue` |

| Method | Default | Meaning |
|---|---|---|
| `run(&self, ctx)` | required | the work |
| `backoff()` | 30 s, 120 s, 600 s | delays between attempts |
| `unique_key(&self)` | `None` | e.g. `Some(format!("invoice:{}", self.order_id))` |
| `before_run`, `after_run` | nothing | hooks around every run |
| `on_retry(attempt, ctx)` | nothing | a failed run will be retried |
| `on_failure(err, ctx)` | nothing | the job failed for good (alert, compensate) |

### `JobError`

| Value | Effect |
|---|---|
| `JobError::retry(msg)` | retried after the backoff delay until `MAX_ATTEMPTS` |
| `JobError::permanent(msg)` | failed now, no more attempts |
| `?` on an `OrmError` | `retry` (database errors are usually temporary) |
| a panic | treated as a failed attempt; the panic location is stored |

### `JobContext`

| Item | Meaning |
|---|---|
| `ctx.job_id`, `ctx.attempt` (1 on the first run), `ctx.max_attempts`, `ctx.queue` | |
| `ctx.db()` | the transaction (with `TRANSACTION = true`) or the shared connection |
| `ctx.is_cancelled()` | `true` after the timeout: long jobs should check it and return |
| `ctx.config()` | the `JobsConfig` |
| `ctx.app_config::<T>()` | a value stored with `jobs::set_app_config(value)` |

Rust cannot kill a thread. On timeout the worker abandons the run (marks
it for retry or failure) and sets `is_cancelled()`; the thread finishes
on its own. Make jobs idempotent: a job may run more than once (after a
timeout or a crash), so check state first ("already sent?").

## Backoff

```rust
fn backoff() -> Backoff {
    Backoff::exponential(10).max(3600).jitter(true)   // 10 s, 20 s, 40 s ... at most 1 h, +-20 %
}
```

| Constructor | Delays |
|---|---|
| `Backoff::schedule(&[30, 120, 600])` | the default; the last value repeats |
| `Backoff::exponential(base)` | `base * 2^(attempt-1)` |
| `Backoff::linear(step)` | `step * attempt` |
| `Backoff::custom(fn(u32) -> u64)` | your function |
| `.max(secs)`, `.jitter(true)` | cap, random +-20 % (spreads retries after an outage) |

## Batches and chains

```rust
// many jobs, followed as one group
let batch_id = Batch::new()
    .named("import-2026-11")
    .allow_failures(true)                  // otherwise one failure marks the batch failed
    .add_job(ImportRow { row: 1 })
    .add_pending(ImportRow { row: 2 }.pending().on_queue("import"))
    .dispatch()?;

let info = Batch::find(batch_id)?;         // Option<BatchInfo>
// BatchInfo { id, name, total, pending, failed, succeeded, allow_failures, created_at, finished_at }

// jobs one after another: each starts only after the previous one succeeded
Chain::new()
    .then(ChargeCard { order_id })
    .then(SendReceipt { order_id })
    .then_pending(AskForReview { order_id }.pending().delay(86_400))
    .dispatch()?;
```

If a chained job fails for good, the rest does not run; `queue:retry <id>`
continues the chain. A chain holds at most 100 jobs. Unique keys are
ignored inside batches and chains.

## Global listeners

```rust
jobs::on_failure(|e| fornthulani_plugin_log::error!("job {} {} failed: {:?}", e.name, e.job_id, e.error));
jobs::on_success(|e| metrics::observe(&e.name, e.duration_ms));
jobs::before_dispatch(|e| { /* ... */ });
jobs::after_dispatch(|e| { /* ... */ });
```

`JobEvent` fields: `job_id`, `name`, `queue`, `attempt`, `duration_ms`,
`error`.

## The worker

Run the same binary a second time:

```bash
cargo run -- queue:work                          # all queues, [jobs] max_concurrency threads
cargo run -- queue:work --queues mail,default    # only these queues, in this order
cargo run -- queue:work --concurrency 8
cargo run -- queue:work --once                   # process what is ready, then exit (cron, tests)
```

Stop it with Ctrl-C or `SIGTERM` (systemd, Docker). A job that was
running at that moment is not lost: jobs left `running` by a stopped or
crashed worker are picked up again by the next worker when their
reservation expires (timeout + 30 s), which is one more reason to make
jobs idempotent. For a clean stop inside your own code, use
`stop_handle()` (below): the worker then finishes the running jobs first. You can run as many workers as you
like, on several machines: each job is claimed by exactly one.

In code: `Worker::new().queues(["mail"]).concurrency(4).once(false).run()?`
returns `WorkerStats`; `worker.stop_handle()` gives an
`Arc<AtomicBool>` to stop it.

## Scheduling

```rust
// src/jobs/mod.rs
pub fn schedule() -> Schedule {
    Schedule::new()
        .job("overdue-reminders", "0 8 * * *", || RemindOverdueTasks {})     // 08:00 UTC daily
        .job("cleanup", "every 10 minutes", || CleanupJob {})
        .job("report", "0 8 * * 1-5", || DailyReport {}).only_in(&["production"])
}
```

Then call `schedule:run` every minute, from cron:

```cron
* * * * * cd /srv/app && ./app schedule:run >> storage/logs/schedule.log 2>&1
```

or a systemd timer. Each due task is dispatched as a normal job, so a
worker must be running.

| Expression (UTC) | Meaning |
|---|---|
| `0 3 * * *` | cron: minute hour day-of-month month day-of-week (`*`, `*/n`, `a`, `a,b`, `a-b`, `a-b/n`; 0 = Sunday) |
| `every minute`, `every hour`, `every day` | |
| `every 5 minutes`, `every 6 hours`, `every 2 days` | |
| `hourly`, `daily` | minute 0, 00:00 |

Intervals shorter than a minute are refused. A wrong expression makes
`schedule:run` fail with the message "schedule task `name`: ..." instead of being
silently ignored; call `jobs::schedule().validate()` in a test to catch
it before deploying.
Running `schedule:run` on several machines is safe: each task carries the
unique key `schedule:<name>:<minute>`, so it fires once per minute.

Operations without a deploy:

- `JOBS_SCHEDULE_ENABLED=false` turns the scheduler off.
- `JOBS_SCHEDULE_DISABLED=cleanup,report` skips tasks.
- `JOBS_SCHEDULE_OVERDUE_REMINDERS="0 9 * * *"` changes one task (the name
  upper-cased, other characters become `_`).

## Commands

| Command | Meaning |
|---|---|
| `queue:work [--once] [--queues a,b] [--concurrency N]` | run the worker |
| `queue:status` | table: queue, pending, running, succeeded, failed, done/hour |
| `queue:monitor` | live status every 2 s |
| `queue:failed [--limit N]` | failed jobs with their errors |
| `queue:retry <id\|all> [--reset-attempts]` | run failed jobs again |
| `queue:forget <id>` | delete one job |
| `queue:flush` | purge old finished jobs (ages from `[jobs]`) |
| `queue:clear [queue]` | delete every pending job (of one queue) |
| `queue:pause <queue>`, `queue:resume <queue>` | stop or restart taking jobs from a queue |
| `schedule:run` | dispatch the tasks due this minute |
| `schedule:list` | the tasks and their expressions |

## `[jobs]` configuration

Every key can be overridden with `JOBS_<KEY>` (for example
`JOBS_MAX_CONCURRENCY=8`).

| Key | Default | Meaning |
|---|---|---|
| `default_queue` | `"default"` | queue of jobs that name none |
| `poll_interval_ms` | `500` in the generated toml (`100` in code) | sleep when nothing is ready |
| `batch_size` | `10` | jobs handled by `queue:work --once` |
| `max_concurrency` | `4` | worker threads |
| `default_timeout_secs` | `60` | |
| `default_max_attempts` | `3` | |
| `purge_succeeded_after_secs` | `86400` (1 day) | for `queue:flush` |
| `purge_failed_after_secs` | `604800` (7 days) | for `queue:flush` |
| `slow_job_threshold_ms` | `5000` | slower jobs are logged as warnings |
| `schedule_enabled` | `true` | |
| `schedule_disabled` | `[]` | task names to skip |

Next: [Reference: policies and observers](#31-reference-policies-and-observers)

---

# 31. Reference: policies and observers

Policies decide who may do what (the policy plugin,
`fornthulani-plugin-policy`). Observers react to model changes (part of
the ORM). Guided introductions: [authorization and
policies](#11-authorization-with-policies) and [observers](#13-observers-and-model-events).

## Policies

```rust
use fornthulani_plugin_policy::{Ability, Can, Decision, Gate, Policy};
```

### The rule: deny by default

These all answer `403 Forbidden`:

- a model without a registered policy
- a policy method you did not write
- a gate name that was never defined
- an instance ability (`Update`, ...) checked without a model

You open access explicitly, one ability at a time.

### Creating a policy

```bash
fornthulani g policy Post             # src/policies/post_policy.rs + registration
fornthulani g resource Post --owned   # resource with an ownership policy already written
```

The example assumes your `User` has `is_admin: bool` and
`email_verified_at: Option<String>` columns (the generated `User` has
only `id`, `email` and `password_hash`; add columns with a migration).

```rust
pub struct PostPolicy;

impl Policy<User, Post> for PostPolicy {
    /// Runs first for every ability. Some(..) decides now, None continues.
    fn before(&self, user: &User, _ability: Ability) -> Option<Decision> {
        user.is_admin.then_some(Decision::Allow)
    }

    fn view_any(&self, _user: &User) -> Decision { Decision::Allow }
    fn view(&self, _user: &User, post: &Post) -> Decision {
        if post.published { Decision::Allow } else { Decision::DenyAsNotFound }   // 404: hide it
    }
    fn create(&self, user: &User) -> Decision {
        Decision::allow_if(user.email_verified_at.is_some())
    }
    fn update(&self, user: &User, post: &Post) -> Decision {
        Decision::allow_if(user.id == Some(post.user_id))
    }
    fn delete(&self, user: &User, post: &Post) -> Decision {
        if user.id != Some(post.user_id) {
            return Decision::deny_with("only the author can delete a post");     // 403 with your message
        }
        Decision::Allow
    }
    // restore, force_delete not written: denied
}
```

Registered in `src/policies/mod.rs` (`g policy` does it):

```rust
pub fn register() {
    Gate::policy(post_policy::PostPolicy);
}
```

### `Ability`

| Ability | Policy method | Needs a model | Typical route |
|---|---|---|---|
| `ViewAny` | `view_any(user)` | no | `GET /posts` |
| `View` | `view(user, model)` | yes | `GET /posts/:id` |
| `Create` | `create(user)` | no | `POST /posts` |
| `Update` | `update(user, model)` | yes | `PUT/PATCH /posts/:id` |
| `Delete` | `delete(user, model)` | yes | `DELETE /posts/:id` |
| `Restore` | `restore(user, model)` | yes | restore a soft-deleted row |
| `ForceDelete` | `force_delete(user, model)` | yes | delete permanently |

`ability.name()` gives `"view_any"`, `"update"`, ...;
`ability.is_class_level()` is true for `ViewAny` and `Create`.

### `Decision`

| Value | Answer |
|---|---|
| `Decision::Allow` | allowed |
| `Decision::deny()` | `403 {"message":"forbidden: This action is unauthorized."}` |
| `Decision::deny_with("msg")` | `403` with your message |
| `Decision::DenyAsNotFound` | `404`: the client cannot tell that the record exists |
| `Decision::allow_if(cond)` | `Allow` or `deny()` |
| `true.into()` / `false.into()` | the same as `allow_if` |

Methods: `is_allowed()`, `into_result()` (`Ok(())`, 403 or 404).

Tip: when a policy has to read the database (for example "owns the
project of this task"), make any error deny, never allow:

```rust
match Project::find(task.project_id) {
    Ok(Some(p)) => Decision::allow_if(user.id == Some(p.user_id)),
    _ => Decision::deny(),
}
```

### Checking in a controller

The app helpers in `src/policies/mod.rs` load the signed-in user too:

```rust
// instance abilities: 401 without a token, then 403/404 when denied
let user = policies::authorize(req, Ability::Update, &post)?;

// class abilities
let user = policies::authorize_class::<Post>(req, Ability::Create)?;
```

Load the model first, then authorize, then change it. The generated
`--owned` controllers follow this order.

### Named gates (abilities without a model class)

```rust
// src/policies/mod.rs, in register()
Gate::define("view-reports", |user: &User| user.is_admin);                 // bool or Decision
Gate::define_for("publish", |user: &User, post: &Post| user.id == Some(post.user_id));
Gate::before(|user: &User, _ability: &str| user.is_admin.then_some(true));
```

```rust
// on a route (after auth::required())
router.get("/reports", reports::index)
    .with(auth::required())
    .with(policies::can("view-reports"));

// in code
if Gate::can(&user, "view-reports") { /* ... */ }
Gate::check_for(&user, "publish", &post)?;     // Ok or 403
```

`Gate::before` runs before every check of that user type (gates and
policies): `Some(true)` allows, `Some(false)` denies, `None` continues.

### `Gate` functions

| Function | Returns |
|---|---|
| `Gate::policy(p)` | register (replaces an earlier policy for the model) |
| `Gate::define(name, f)`, `Gate::define_for(name, f)` | named gates |
| `Gate::before(f)` | global hook |
| `Gate::authorize(&user, ability, &model)` | `Ok(())` / 403 / 404 |
| `Gate::authorize_class::<User, Post>(&user, ability)` | the same for `ViewAny` / `Create` |
| `Gate::allows`, `Gate::denies` | `bool` |
| `Gate::inspect`, `Gate::inspect_class` | the `Decision` |
| `Gate::can(&user, name)`, `Gate::can_for(&user, name, &model)` | `bool` |
| `Gate::check(&user, name)`, `Gate::check_for(..)` | `Ok(())` / 403 |
| `Gate::inspect_gate`, `Gate::inspect_gate_for` | the `Decision` |
| `Gate::has_policy::<User, Post>()` | `bool` |
| `Gate::forget()` | remove everything (tests) |
| `Can::new(name, resolve_user)` | route middleware (`policies::can(name)` builds it) |

### Testing a policy

Policies are plain structs, so test them without HTTP:

```rust
#[test]
fn only_the_author_can_update() {
    let author = User { id: Some(1), ..Default::default() };
    let other = User { id: Some(2), ..Default::default() };
    let post = Post { user_id: 1, ..Default::default() };
    assert!(PostPolicy.update(&author, &post).is_allowed());
    assert!(!PostPolicy.update(&other, &post).is_allowed());
}
```

(This needs `Default` on the models; add `#[derive(Default)]` or build
the values field by field.)

## Observers

```rust
use fornthulani_plugin_orm::{Executor, Model, ModelObserver, OrmError, OrmResult};
use serde_json::{Map, Value};
```

### Creating an observer

```bash
fornthulani g observer Task           # src/observers/task_observer.rs + registration
```

```rust
pub struct TaskObserver;

impl ModelObserver<Task> for TaskObserver {
    /// Before INSERT: may change the attributes.
    fn creating(&self, attrs: &mut Map<String, Value>, _ex: &dyn Executor) -> OrmResult<()> {
        if let Some(Value::String(title)) = attrs.get_mut("title") {
            *title = title.trim().to_string();
        }
        Ok(())
    }

    /// After INSERT, inside the same write: dispatch_on(ex) keeps job and row together.
    fn created(&self, task: &Task, ex: &dyn Executor) -> OrmResult<()> {
        if let (Some(id), Some(_)) = (task.id, &task.due_on) {
            SendTaskReminder { task_id: id }.dispatch_on(ex)?;
        }
        Ok(())
    }

    /// Before UPDATE: refuse a change by returning an error.
    fn updating(&self, task: &Task, changes: &mut Map<String, Value>, _ex: &dyn Executor) -> OrmResult<()> {
        if task.done && changes.contains_key("title") {
            return Err(OrmError::Rejected("a finished task cannot be renamed".into()));  // 422
        }
        Ok(())
    }
}
```

Registered in `src/observers/mod.rs`, called at startup by the server and
the worker:

```rust
pub fn register() {
    crate::models::task::Task::observe(task_observer::TaskObserver);
}
```

### Hooks and their order

| Operation | Order |
|---|---|
| `Model::create`, `save` (new) | `saving` -> `creating` -> INSERT -> `created` -> `saved` |
| `update`, `save` (existing) | `saving` -> `updating` -> UPDATE -> `updated` -> `saved` |
| `delete` (soft or hard) | `deleting` -> DELETE -> `deleted` |
| `restore` | `restoring` -> UPDATE -> `restored` |

| Hook | Arguments | Can change data |
|---|---|---|
| `saving(attrs, ex)` | the columns about to be written | yes |
| `creating(attrs, ex)` | the columns of the new row | yes |
| `updating(model, changes, ex)` | the row before, the changed columns | yes |
| `created`, `updated`, `saved`, `deleting`, `deleted`, `restoring`, `restored` `(model, ex)` | the model | no |

Rules:

- Implement only the hooks you need; the others do nothing.
- Returning `Err` from any hook cancels the operation. Inside a
  transaction everything is rolled back. `OrmError::Rejected(msg)`
  reaches the client as `422 {"message":"unprocessable: msg"}`; other
  errors become generic 400 / 409 / 500 answers so internals never leak.
- Use `ex` (the executor you receive) for any extra query or
  `dispatch_on(ex)`, so it is part of the same transaction.
- The model's own hook methods (`fn creating(..)` in `impl Model`) run
  first, then observers in registration order. A model can also register
  its observers itself in `fn boot() { Self::observe(..); }`.
- Bulk operations (`insert_many`, `upsert`, query `update()` /
  `delete()`) never fire events.

### Switching events off

```rust
User::without_events(|| User::create(&row))?;   // observers skipped on this thread; model hooks still run
User::forget_observers();                       // remove all (tests)
```

### Counting events (debugging)

```rust
use fornthulani_plugin_orm::ModelEvent;
ModelEvent::Created.fired_for("tasks");   // u64
ModelEvent::counters();                   // every (table, event) -> count
ModelEvent::reset_counters();
```

### Observer or job

Keep observers short: they run inside the request. Anything slow (email,
HTTP calls, image resizing) goes into a [job](#30-reference-jobs-queues-and-scheduling) that
the observer dispatches with `dispatch_on(ex)`.

Next: [Reference: configuration and commands](#32-reference-configuration-and-commands)

---

# 32. Reference: configuration and commands

Every setting, every environment variable and every command in one place.
Guided introduction: [configuration](#4-configuration-and-secrets).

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

See the table in [chapter 30](#jobs-configuration).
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
[chapter 24](#24-model-field-types). `id`, `created_at`, `updated_at` and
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

More detail: [project structure](#3-project-structure).

Next: [Glossary](#33-glossary)

---

# 33. Glossary

Short definitions of the words used in this guide, with the chapter that
explains each one.

| Word | Meaning | Chapter |
|---|---|---|
| Ability | an action a policy decides on: `ViewAny`, `View`, `Create`, `Update`, `Delete`, `Restore`, `ForceDelete` | [31](#31-reference-policies-and-observers) |
| API-only | fornthulani serves JSON (or MessagePack), never HTML templates; the frontend is a separate app | [16](#16-using-it-with-vuejs-or-any-frontend) |
| API key | a long random secret that identifies a service; stored as a SHA-256 digest | [29](#29-reference-authentication-and-security) |
| Argon2id | the password hashing algorithm used by `PasswordHasher` | [29](#29-reference-authentication-and-security) |
| Backoff | the wait between two attempts of a failed job | [30](#30-reference-jobs-queues-and-scheduling) |
| Batch (jobs) | a group of jobs followed together | [30](#30-reference-jobs-queues-and-scheduling) |
| Batch (migrations) | the migrations run by one `migrate` command; `migrate:rollback` undoes one batch | [25](#25-reference-schema-and-migrations) |
| Bearer token | `Authorization: Bearer <token>`: how a client sends its JWT | [10](#10-authentication) |
| Cast | the conversion between a database value and a Rust field (dates, JSON, booleans, encrypted) | [24](#24-model-field-types) |
| Chain | jobs that run one after another | [30](#30-reference-jobs-queues-and-scheduling) |
| Claims | the data inside a JWT (`sub`, `exp`, your own fields) | [29](#29-reference-authentication-and-security) |
| Controller | a function `fn(&Request, &Params) -> Result<Response, ThulaniError>` | [06](#6-controllers-requests-and-responses) |
| CORS | the browser rule that decides which websites may call your API | [28](#cors-cors-plugin) |
| CSRF | an attack on cookie-based logins; not a risk for bearer tokens | [29](#29-reference-authentication-and-security) |
| Cursor pagination | "next page after this row"; fast on large tables | [26](#26-reference-models-and-queries) |
| Decision | the answer of a policy: `Allow`, `Deny`, `DenyAsNotFound` | [31](#31-reference-policies-and-observers) |
| Deny by default | anything not explicitly allowed is refused | [11](#11-authorization-with-policies) |
| Edition 2024 | the Rust language edition every fornthulani crate uses (Rust 1.89 or newer) | [01](#1-installation) |
| Executor | a connection or an open transaction; `*_on(ex)` methods run on it | [26](#26-reference-models-and-queries) |
| `FILLABLE` | the columns a client may set through `create` / `update` (mass-assignment protection) | [24](#24-model-field-types) |
| FormRequest | a struct with validation rules, read with `req.validated::<T>()` | [27](#27-reference-validation) |
| Gate | a named ability not tied to a model (`"view-reports"`) | [31](#31-reference-policies-and-observers) |
| Generator | the `fornthulani` command that creates projects and code | [32](#32-reference-configuration-and-commands) |
| Global scope | a condition added to every query of a model (tenant, published) | [26](#26-reference-models-and-queries) |
| Idempotent | running it twice has the same effect as once; jobs should be | [30](#30-reference-jobs-queues-and-scheduling) |
| JWT | a signed token that proves who the client is | [29](#29-reference-authentication-and-security) |
| Middleware | code that runs before and after controllers (auth, rate limit, CORS, logging) | [28](#middleware) |
| Migration | a versioned change to the database schema, with `up` and `down` | [25](#25-reference-schema-and-migrations) |
| Model | a Rust struct mapped to a table | [26](#26-reference-models-and-queries) |
| Nullable | a column that may be empty (`NULL`); `field:type?` in the generator, `Option<T>` in Rust | [24](#24-model-field-types) |
| Observer | code that runs when a model is created, updated, deleted or restored | [31](#31-reference-policies-and-observers) |
| `--owned` | a resource whose rows belong to the user who created them | [02](#2-your-first-api-in-10-minutes) |
| Plugin | a crate that adds a feature (auth, ORM, jobs, ...) through middleware and helpers | [20](#20-writing-plugins) |
| Policy | the rules for one model: who may view, create, update, delete | [31](#31-reference-policies-and-observers) |
| Queue | a named list of jobs waiting for a worker | [30](#30-reference-jobs-queues-and-scheduling) |
| Rate limit | the maximum number of requests per client in a time window | [29](#29-reference-authentication-and-security) |
| Relation | a link between models: `belongs_to`, `has_many`, `has_one`, `belongs_to_many` | [26](#26-reference-models-and-queries) |
| Request id | a value in `X-Request-Id` that links a response to its log line | [28](#28-reference-http-requests-responses-routing-server) |
| Resource | the five REST routes of a model (index, show, store, update, destroy) | [05](#5-routing) |
| Rule | one validation check (`required`, `email`, `max:255`, ...) | [27](#27-reference-validation) |
| Schedule | recurring tasks (cron) dispatched by `schedule:run` | [30](#30-reference-jobs-queues-and-scheduling) |
| Seeder | code that fills the database with starting or demo data | [25](#25-reference-schema-and-migrations) |
| Service | business logic without HTTP, called from controllers, jobs and tests | [19](#19-large-projects-and-microservices) |
| Soft delete | marking a row deleted (`deleted_at`) instead of removing it | [26](#26-reference-models-and-queries) |
| Transaction | several writes that succeed or fail together | [26](#26-reference-models-and-queries) |
| Unique job | at most one pending job with the same key | [30](#30-reference-jobs-queues-and-scheduling) |
| Worker | the process that runs jobs: `cargo run -- queue:work` | [30](#30-reference-jobs-queues-and-scheduling) |

Back to the [table of contents](README.md).

---
