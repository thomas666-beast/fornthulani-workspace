# 31. Reference: policies and observers

Policies decide who may do what (the policy plugin,
`fornthulani-plugin-policy`). Observers react to model changes (part of
the ORM). Guided introductions: [authorization and
policies](11-authorization-policies.md) and [observers](13-observers.md).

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
HTTP calls, image resizing) goes into a [job](30-reference-jobs.md) that
the observer dispatches with `dispatch_on(ex)`.

Next: [Reference: configuration and commands](32-reference-config-cli.md)
