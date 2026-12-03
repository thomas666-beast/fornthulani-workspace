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

Next: [Configuration and secrets](04-configuration.md).
