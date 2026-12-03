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

You need the tools from [chapter 1](01-installation.md): Rust 1.89 or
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
"may be empty"). Every type is described in [chapter 24](24-model-types.md).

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
[chapter 24](24-model-types.md).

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

The exact wording of each message is listed in [chapter 27](27-reference-validation.md)
and [chapter 28](28-reference-http.md).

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
[chapter 24](24-model-types.md).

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

[Chapter 16](16-frontend-vue.md) has a complete Vue 3 client with a login
form, an API helper and error handling.

## 16. Production

Short version (details in [chapter 18](18-deployment.md)):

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
| Tables, columns, foreign keys | `src/migrations/` | [9](09-migrations-seeders.md), [25](25-reference-schema-migrations.md) |
| Models, casts, relations | `src/models/` | [8](08-database-models.md), [24](24-model-types.md), [26](26-reference-models-queries.md) |
| Validation | `src/requests/` | [7](07-validation.md), [27](27-reference-validation.md) |
| Endpoints | `src/controllers/`, `src/routes/` | [5](05-routing.md), [6](06-controllers.md), [28](28-reference-http.md) |
| Register, login, tokens, rate limits | `controllers/auth.rs` | [10](10-authentication.md), [29](29-reference-auth-security.md) |
| Ownership rules | `src/policies/` | [11](11-authorization-policies.md), [31](31-reference-policies-observers.md) |
| On create / on update | `src/observers/` | [13](13-observers.md), [31](31-reference-policies-observers.md) |
| Queue, retries, schedule | `src/jobs/` | [14](14-jobs-queues.md), [30](30-reference-jobs.md) |
| Settings and commands | `fornthulani.toml`, `src/main.rs` | [4](04-configuration.md), [32](32-reference-config-cli.md) |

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

Next: [Model field types](24-model-types.md)
