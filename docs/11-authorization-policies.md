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

Next: [Security](12-security.md).
