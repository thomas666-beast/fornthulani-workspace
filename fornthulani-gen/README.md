# fornthulani-gen

The `fornthulani` command line tool. It creates API projects and adds
models, migrations, validation, CRUD controllers, policies, observers,
jobs and plugins to them.
The output is plain Rust you own and can edit freely.

## Install

```sh
cargo install --path fornthulani-gen --force     # from this workspace
fornthulani --version
```

## Create a project

```sh
fornthulani new shop                  # API only: routes, controllers, logging, CORS
fornthulani new shop --db sqlite      # + ORM, migrations, validation, JWT auth
fornthulani new shop --db postgres
fornthulani new shop --db mysql       # MySQL 8+ / MariaDB 10.5+ (alias: --db mariadb)
```

`fornthulani generate app <name>` and `--orm` (same as `--db sqlite`) still
work. Only the driver you pick is compiled into the project.

Dependency source:

| Flag | Meaning |
|---|---|
| `--fornthulani-path <dir>` | local checkout (default `../fornthulani`) |
| `--fornthulani-version <v>` | crates.io, e.g. `0.2` |

## First run

```sh
cd shop
# PostgreSQL / MySQL: set DATABASE_URL in .env first
cargo run -- migrate --seed     # tables + a development demo user
cargo run                       # http://127.0.0.1:8080
./curl.sh                       # smoke test: hello, echo, login, /me, logs
```

## Add code

Run inside the project (any subdirectory). `g` and `make` are aliases of `generate`.

```sh
fornthulani g resource Post title:string body:text? published:bool
fornthulani g resource Order total:float note:text? --owned   # + user_id owner and an owner-only policy
fornthulani g model Tag name:string
fornthulani g request Comment body:text
fornthulani g migration add_slug_to_posts
fornthulani g route health
fornthulani g controller reports
fornthulani g service billing
fornthulani g plugin audit
fornthulani g policy Post                     # src/policies/post_policy.rs, registered
fornthulani g observer Post                   # src/observers/post_observer.rs, registered
fornthulani g job SendDigest                  # src/jobs/send_digest.rs, registered with the worker
fornthulani g package my-rate-limit           # standalone crate fornthulani-plugin-my-rate-limit
```

`policy`, `observer` and `job` need a database app (`--db ...`). `policy`
and `observer` need the model to exist (`src/models/post.rs`).

Field types: `string`, `text`, `email`, `integer`, `bigint`, `float`, `decimal`,
`bool`, `date`, `datetime`, `json`, `uuid` and `foreign` (for `<name>_id`
columns linked to `<plural name>.id`). See
[docs/24-model-types.md](../docs/24-model-types.md) for what each one becomes.
Add `?` for nullable (`body:text?`).

`resource` creates the model, migration, Store/Update validation, a CRUD
controller and routes:

| Method | Path | Auth |
|---|---|---|
| GET | `/posts?page=&per_page=&sort=-id` | public |
| GET | `/posts/:id` | public |
| POST | `/posts` | Bearer token |
| PUT / PATCH | `/posts/:id` | Bearer token |
| DELETE | `/posts/:id` | Bearer token |

With `--owned`, the table gets a `user_id` column that is set from the
token on create (never from the request body), and the generated policy
lets only the owner update or delete. Its write routes call
`policies::authorize(..)`.

Pagination is capped, `sort` only accepts listed columns, and only
`FILLABLE` columns can be written (mass-assignment safe).

### Folders (`admin/orders`)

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

## Database commands

```sh
cargo run -- migrate                 # pending migrations
cargo run -- migrate --seed          # ... then seeders
cargo run -- migrate:status
cargo run -- migrate:rollback --step=2
cargo run -- migrate:fresh --seed    # drops everything; refused in production without --force
cargo run -- db:seed --class=DemoUserSeeder
```

## Queue and scheduler commands

```sh
cargo run -- queue:work                       # all queues (use --queues 'critical,*' to order them)
cargo run -- queue:work --once                # run one job and exit
cargo run -- queue:status
cargo run -- queue:failed
cargo run -- queue:retry all
cargo run -- schedule:run                     # call every minute from cron
cargo run -- schedule:list
```

## Generated project

```
shop/
  .env                 secrets (JWT, CSRF, API key, DATABASE_URL), gitignored, mode 0600
  .env.example         committed template without values
  fornthulani.toml     settings, no secrets, committed
  curl.sh              smoke test
  src/
    main.rs            starts the server or runs a database command
    config.rs          fornthulani.toml + .env + environment variables
    app.rs             builds the router
    routes/            URL -> controller, one file per resource
    controllers/       request handlers
    requests/          validation rules
    models/            ORM models
    migrations/        schema changes, in order
    seeders.rs         seed data
    policies/          who may do what (deny by default)
    observers/         creating, created, updating, ... hooks
    jobs/              background jobs and the schedule
    services/          business logic
    plugins/           logging, CORS, auth wiring
```

Configuration is read once at startup. Lookup order: real environment
variable, then `.env`, then `fornthulani.toml`, then defaults.

| Variable | Purpose |
|---|---|
| `APP_ENV` | `production`: strict startup checks, destructive commands need `--force` |
| `HOST`, `PORT` | listen address |
| `DATABASE_DRIVER`, `DATABASE_URL` | database |
| `JWT_SECRET` | at least 32 bytes, startup fails otherwise |
| `CSRF_SECRET`, `API_KEY` | optional auth features |
| `CORS_ALLOWED_ORIGINS` | comma separated, empty = CORS off |
| `LOGGING_APP_LOG` | main log file |

## Security defaults of generated apps

- Fresh random secrets per project, written only to the gitignored `.env`.
- Startup refuses a short `JWT_SECRET` and, in production, the example database password.
- `Debug` output of the config redacts secrets.
- Login is rate limited (`login_rate_per_minute`, default 5), plus a global limit.
- The demo user seeder refuses to run in production.
- Write routes of generated resources require a JWT.
- CORS is off until you list origins. `*` never sends credentials.
- The server runs in JSON-only API mode (JSON errors, API security headers), in development too.
- Generated policies deny every ability you do not write; `--owned` resources are owner-only for writes.

## Design

- Never overwrites a file; `mod.rs` files are appended to, so your edits stay.
- No template engine or build step: templates are Rust string constants.
- Nothing in the framework depends on the generator. Delete or rewrite any generated file.

## Step-by-step guide

See [`docs/`](../docs/README.md) in the workspace: installation, a first
project, every generator, security, Vue.js, testing and deployment.

## License

MIT or Apache-2.0, at your option.
