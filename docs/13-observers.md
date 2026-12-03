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

Next: [Jobs, queues and scheduling](14-jobs-queues.md).
