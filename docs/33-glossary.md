# 33. Glossary

Short definitions of the words used in this guide, with the chapter that
explains each one.

| Word | Meaning | Chapter |
|---|---|---|
| Ability | an action a policy decides on: `ViewAny`, `View`, `Create`, `Update`, `Delete`, `Restore`, `ForceDelete` | [31](31-reference-policies-observers.md) |
| API-only | fornthulani serves JSON (or MessagePack), never HTML templates; the frontend is a separate app | [16](16-frontend-vue.md) |
| API key | a long random secret that identifies a service; stored as a SHA-256 digest | [29](29-reference-auth-security.md) |
| Argon2id | the password hashing algorithm used by `PasswordHasher` | [29](29-reference-auth-security.md) |
| Backoff | the wait between two attempts of a failed job | [30](30-reference-jobs.md) |
| Batch (jobs) | a group of jobs followed together | [30](30-reference-jobs.md) |
| Batch (migrations) | the migrations run by one `migrate` command; `migrate:rollback` undoes one batch | [25](25-reference-schema-migrations.md) |
| Bearer token | `Authorization: Bearer <token>`: how a client sends its JWT | [10](10-authentication.md) |
| Cast | the conversion between a database value and a Rust field (dates, JSON, booleans, encrypted) | [24](24-model-types.md) |
| Chain | jobs that run one after another | [30](30-reference-jobs.md) |
| Claims | the data inside a JWT (`sub`, `exp`, your own fields) | [29](29-reference-auth-security.md) |
| Controller | a function `fn(&Request, &Params) -> Result<Response, ThulaniError>` | [06](06-controllers.md) |
| CORS | the browser rule that decides which websites may call your API | [28](28-reference-http.md#cors-cors-plugin) |
| CSRF | an attack on cookie-based logins; not a risk for bearer tokens | [29](29-reference-auth-security.md) |
| Cursor pagination | "next page after this row"; fast on large tables | [26](26-reference-models-queries.md) |
| Decision | the answer of a policy: `Allow`, `Deny`, `DenyAsNotFound` | [31](31-reference-policies-observers.md) |
| Deny by default | anything not explicitly allowed is refused | [11](11-authorization-policies.md) |
| Edition 2024 | the Rust language edition every fornthulani crate uses (Rust 1.89 or newer) | [01](01-installation.md) |
| Executor | a connection or an open transaction; `*_on(ex)` methods run on it | [26](26-reference-models-queries.md) |
| `FILLABLE` | the columns a client may set through `create` / `update` (mass-assignment protection) | [24](24-model-types.md) |
| FormRequest | a struct with validation rules, read with `req.validated::<T>()` | [27](27-reference-validation.md) |
| Gate | a named ability not tied to a model (`"view-reports"`) | [31](31-reference-policies-observers.md) |
| Generator | the `fornthulani` command that creates projects and code | [32](32-reference-config-cli.md) |
| Global scope | a condition added to every query of a model (tenant, published) | [26](26-reference-models-queries.md) |
| Idempotent | running it twice has the same effect as once; jobs should be | [30](30-reference-jobs.md) |
| JWT | a signed token that proves who the client is | [29](29-reference-auth-security.md) |
| Middleware | code that runs before and after controllers (auth, rate limit, CORS, logging) | [28](28-reference-http.md#middleware) |
| Migration | a versioned change to the database schema, with `up` and `down` | [25](25-reference-schema-migrations.md) |
| Model | a Rust struct mapped to a table | [26](26-reference-models-queries.md) |
| Nullable | a column that may be empty (`NULL`); `field:type?` in the generator, `Option<T>` in Rust | [24](24-model-types.md) |
| Observer | code that runs when a model is created, updated, deleted or restored | [31](31-reference-policies-observers.md) |
| `--owned` | a resource whose rows belong to the user who created them | [02](02-first-project.md) |
| Plugin | a crate that adds a feature (auth, ORM, jobs, ...) through middleware and helpers | [20](20-plugins.md) |
| Policy | the rules for one model: who may view, create, update, delete | [31](31-reference-policies-observers.md) |
| Queue | a named list of jobs waiting for a worker | [30](30-reference-jobs.md) |
| Rate limit | the maximum number of requests per client in a time window | [29](29-reference-auth-security.md) |
| Relation | a link between models: `belongs_to`, `has_many`, `has_one`, `belongs_to_many` | [26](26-reference-models-queries.md) |
| Request id | a value in `X-Request-Id` that links a response to its log line | [28](28-reference-http.md) |
| Resource | the five REST routes of a model (index, show, store, update, destroy) | [05](05-routing.md) |
| Rule | one validation check (`required`, `email`, `max:255`, ...) | [27](27-reference-validation.md) |
| Schedule | recurring tasks (cron) dispatched by `schedule:run` | [30](30-reference-jobs.md) |
| Seeder | code that fills the database with starting or demo data | [25](25-reference-schema-migrations.md) |
| Service | business logic without HTTP, called from controllers, jobs and tests | [19](19-large-projects.md) |
| Soft delete | marking a row deleted (`deleted_at`) instead of removing it | [26](26-reference-models-queries.md) |
| Transaction | several writes that succeed or fail together | [26](26-reference-models-queries.md) |
| Unique job | at most one pending job with the same key | [30](30-reference-jobs.md) |
| Worker | the process that runs jobs: `cargo run -- queue:work` | [30](30-reference-jobs.md) |

Back to the [table of contents](README.md).
