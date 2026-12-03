# Changelog

Workspace-level changes. Per-crate details for the core are in
[fornthulani/CHANGELOG.md](fornthulani/CHANGELOG.md).

## Unreleased

### Breaking changes

- Generated apps keep secrets in `.env` (gitignored, mode `0600`), not in
  `fornthulani.toml`. Move `jwt_secret`, `csrf_secret`, `api_key` and any
  database password to `.env` or real environment variables.
- Generated apps refuse to start when `JWT_SECRET` is shorter than 32 bytes.
- Generated resource routes require a JWT for `POST`, `PUT`, `PATCH` and
  `DELETE`. Remove `.with(auth::required())` in `src/routes/<name>.rs` to reopen one.
- The demo user is created by a seeder (`migrate --seed`) instead of a
  migration, and that seeder refuses to run in production.
- MSRV is Rust 1.89 (required by current dependencies). All crates use edition 2024.
- `fornthulani-plugin-orm` 0.4.0: new `OrmError::Rejected(String)` variant
  (an observer or model hook refused the change; answers `422` with the
  message). Code that matches `OrmError` exhaustively needs a new arm.
- `fornthulani-plugin-jobs`: a worker started without `--queues` now serves
  **every** queue (it used to serve only `default`). Use `--queues default`
  for the old behaviour, or `--queues 'critical,*'` to order them.
- `fornthulani-gen` 0.7.0: `g package <name>` now names the crate
  `fornthulani-plugin-<name>` (a `fornthulani-plugin-` prefix in `<name>` is
  no longer doubled) and creates it in a folder of the same name.

### Added

- `fornthulani-gen`: `new <app> --fornthulani-version latest` asks crates.io
  (via `cargo search`) for the newest version of every fornthulani crate;
  crates it cannot find keep the built-in version, with a warning.
- `fornthulani-gen`: folders for `route`, `controller`, `service`,
  `request` and `resource` (`g resource admin/Order ...` -> `/admin/orders`,
  `crate::controllers::admin::order`, route names `admin.orders.*`). Each
  folder gets one `router.group(..)`; folders can be nested up to 3 deep.
  A folder `resource` reuses an existing model, table and policy. Flat
  names generate exactly the same files as before; other commands refuse
  folders instead of silently turning `admin/x` into `admin_x`.
- Complete documentation: a from-zero tutorial that builds the
  `examples/taskboard` app (`docs/23`), reference chapters for model
  types, schema, queries, validation, HTTP, auth and security, jobs,
  policies and observers, configuration and commands (`docs/24`-`32`), a
  glossary, and the whole guide in one file
  (`docs/fornthulani-complete-guide.md`).
- `examples/taskboard`: the finished tutorial app, with an end-to-end
  `check.sh`.

- MySQL 8+ / MariaDB 10.5+ driver in `fornthulani-plugin-orm` (features
  `mysql`, `mysql-tls`): pooled, health-checked, strict ANSI session mode,
  UTC, `utf8mb4`, statement timeouts, verified TLS, exact `DECIMAL`, ISO UTC
  timestamps, error mapping to 400 / 409 / 500. The full ORM, validation and
  feature test suites run on it.
- `fornthulani-plugin-jobs` feature `mysql`; all job tests run on SQLite,
  PostgreSQL and MariaDB.
- `PgBuilder::search_path`.
- CLI: `fornthulani new <name> --db sqlite|postgres|mysql`, `g` and `make`
  aliases, help text for every generator.
- Generator field types `bigint`, `decimal` (alias `money`), `date`,
  `datetime` (alias `timestamp`), `json`, `uuid` and `foreign` (alias
  `references`): the right column, Rust type, cast and validation rule
  (`foreign` adds a constrained, indexed key and an `exists:` rule).
  Tested end to end on SQLite, PostgreSQL and MariaDB.
- Generated apps: `.env` / `.env.example`, config lookup env > `.env` >
  `fornthulani.toml`, `[database] max_connections` / `statement_timeout_ms`,
  `[cors] allowed_origins` (off by default), `POST /echo` JSON example,
  `migrate`, `migrate:status`, `migrate:rollback`, `migrate:fresh`, `db:seed`
  commands, idempotent seeders, configurable login rate limit and token TTL.
- Workspace `README.md`, `SECURITY.md`, CI with PostgreSQL and MariaDB
  services, an MSRV job, and a job that builds generated apps.
- New crate `fornthulani-plugin-policy` 0.1.0: Laravel-style policies
  (`view_any`, `view`, `create`, `update`, `delete`, `restore`,
  `force_delete`, `before`) and gates, deny by default, `DenyAsNotFound`
  to hide records with `404`.
- Jobs: chains (`Chain::new().then(..)`, the next job runs only after the
  previous one succeeds), alongside batches, unique jobs, backoff and the
  scheduler.
- Generator: `g policy <Model>`, `g observer <Model>`, `g job <Name>`
  (each one registered for you), `g resource ... --owned` (a `user_id`
  owner column set from the token, plus an owner-only policy), and an
  example `UserObserver` that queues a welcome email in the same
  transaction as the new user.
- Core: `ServerHandle::shutdown()` now waits (up to 30 s) for requests in
  progress before the accept thread returns.
- `docs/`: a 22-chapter step-by-step guide (installation, first project,
  routing, validation, models, migrations, authentication, policies,
  security, observers, jobs, logging, Vue.js frontend, testing, deployment
  with Docker, large projects and microservices, plugins, troubleshooting,
  Laravel cheat sheet).
- CI: `cargo audit` job; generated apps are built with a resource,
  a job, an observer and a policy; a generated plugin package is tested.

### Fixed

- Generated `update` endpoints: sending `null` for a nullable field now
  clears it (`{"due_on": null}`); before, serde treated it as "not sent".
  `Update<Model>::NULLABLE` lists the fields that may be cleared.
- The generator gives every new migration a timestamp later than the
  existing ones, so resources generated within the same second (a table
  and another one with a foreign key to it) always migrate in order.

- Generated ORM apps did not compile (`Migration` literal missing
  `within_transaction`); generated migrations now use `Migration::new`.
- Generated `Cargo.toml` pinned versions that do not exist on crates.io and
  pulled unused features (auth `sqlite`, every database driver).
- Generated config printed secrets through `Debug`; it now redacts them.
- Destructive migrations and demo seeders now also respect `APP_ENV` from `.env`.
- MySQL `DATETIME` text decoding no longer drops a trailing `0` from whole seconds.
- Job worker counter uses a `compare_exchange` loop instead of `fetch_update`.
- `msgpack-body` dependency version, invalid `[toolchain]` table in a manifest,
  edition mismatches between crates.
- `START-HERE.md` no longer claims the code was never compiled.
- `g package` produced a crate that did not compile (doubled `{{ }}` in
  `src/lib.rs` and the tests), used edition 2021 and pulled `reqwest`; it
  now uses edition 2024 and its tests need no extra dependency.
- Generator: new `pub mod` lines are inserted after the existing ones (not
  at the end of the file), and `g policy User` no longer imports `User`
  twice.
- Generated apps use the JSON API server mode in development too, so
  errors look the same as in production.
