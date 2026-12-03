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
[chapter 32](32-reference-config-cli.md#generating-into-folders).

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

Next: [Writing plugins](20-plugins.md).
