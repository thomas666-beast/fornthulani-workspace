# fornthulani-plugin-policy

Laravel-style authorization for [fornthulani](../fornthulani): **policies**
(one struct per model with `view`, `update`, `delete`, ...) and **gates**
(named abilities such as `"view-reports"`).

Security first: everything is **denied by default**. A model without a
policy, an ability that was never defined, or a policy method you did not
write all answer `403 Forbidden`. Forgetting a rule can never open a door.

- No macros, no async, no database code: it works with any user and model types.
- Policies are looked up by type (`TypeId`), so there are no strings to mistype.
- `Decision::DenyAsNotFound` answers `404` to hide that a private record exists.
- Thread-safe registry, set up once at startup.

## Install

```toml
[dependencies]
fornthulani-plugin-policy = { path = "../fornthulani-plugin-policy" }
```

A project made with `fornthulani new <app> --db ...` already has it, plus
`src/policies/mod.rs` with the helpers shown below.

## A policy

```rust
use fornthulani_plugin_policy::{Ability, Decision, Policy};

pub struct PostPolicy;

impl Policy<User, Post> for PostPolicy {
    /// Runs first. `Some(..)` decides, `None` continues.
    fn before(&self, user: &User, _ability: Ability) -> Option<Decision> {
        user.is_admin.then_some(Decision::Allow)
    }
    fn view_any(&self, _: &User) -> Decision { Decision::Allow }
    fn view(&self, _: &User, _: &Post) -> Decision { Decision::Allow }
    fn create(&self, _: &User) -> Decision { Decision::Allow }
    fn update(&self, user: &User, post: &Post) -> Decision {
        Decision::allow_if(user.id == Some(post.user_id))
    }
    fn delete(&self, user: &User, post: &Post) -> Decision {
        if post.published {
            return Decision::deny_with("Published posts can not be deleted.");
        }
        Decision::allow_if(user.id == Some(post.user_id))
    }
    // restore, force_delete: not written, so denied
}
```

Register it once at startup:

```rust
use fornthulani_plugin_policy::Gate;

Gate::policy(PostPolicy);
```

## Checking

```rust
use fornthulani_plugin_policy::{Ability, Gate};

Gate::authorize(&user, Ability::Update, &post)?;               // Err(403) when denied
Gate::authorize_class::<User, Post>(&user, Ability::Create)?;  // no instance needed

if Gate::allows(&user, Ability::Delete, &post) { /* show the button */ }
let decision = Gate::inspect(&user, Ability::Delete, &post);   // the Decision itself
```

In a generated app the helpers in `src/policies/mod.rs` also load the
signed-in user from the token (`401` without one):

```rust
let user = policies::authorize(req, Ability::Update, &post)?;
let user = policies::authorize_class::<Post>(req, Ability::Create)?;
```

## Abilities

| Ability | Policy method | Needs a model | Laravel |
|---|---|---|---|
| `ViewAny` | `view_any(user)` | no | `viewAny` |
| `View` | `view(user, model)` | yes | `view` |
| `Create` | `create(user)` | no | `create` |
| `Update` | `update(user, model)` | yes | `update` |
| `Delete` | `delete(user, model)` | yes | `delete` |
| `Restore` | `restore(user, model)` | yes | `restore` |
| `ForceDelete` | `force_delete(user, model)` | yes | `forceDelete` |

`authorize_class` with an ability that needs a model is denied.

## Decisions

| Decision | Answer |
|---|---|
| `Decision::Allow` | continue |
| `Decision::deny()` | `403 {"message":"forbidden: This action is unauthorized."}` |
| `Decision::deny_with("...")` | `403` with your message |
| `Decision::DenyAsNotFound` | `404` (the client can not tell that the record exists) |
| `Decision::allow_if(cond)` / `bool.into()` | `Allow` or `deny()` |

## Gates (named abilities)

```rust
Gate::define("view-reports", |u: &User| u.is_admin);                 // bool or Decision
Gate::define_for("publish", |u: &User, p: &Post| u.id == Some(p.user_id));

Gate::check(&user, "view-reports")?;                 // 403 when denied or undefined
Gate::check_for(&user, "publish", &post)?;
let ok = Gate::can(&user, "view-reports");
```

On a route, with the `Can` middleware (Laravel's `->can(...)`):

```rust
use fornthulani_plugin_policy::Can;

router
    .get("/reports", reports::index)
    .with(auth::required())
    .with(Can::new("view-reports", auth::user));     // resolve the user, then check
```

## Before hooks

A hook for **every** check of a user type, gates and policies alike:

```rust
Gate::before(|user: &User, _ability: &str| user.is_admin.then_some(true));
```

`Some(true)` allows, `Some(false)` denies, `None` continues to the policy.
Hooks run before the policy's own `before`.

## Testing

Policies are plain structs, so test them directly:

```rust
#[test]
fn only_the_owner_updates() {
    let owner = User { id: Some(1), is_admin: false };
    let other = User { id: Some(2), is_admin: false };
    let post = Post { user_id: 1, published: false };
    assert!(PostPolicy.update(&owner, &post).is_allowed());
    assert!(!PostPolicy.update(&other, &post).is_allowed());
}
```

The registry is global; `Gate::forget()` clears it between tests that
register different rules.

## Generator

```sh
fornthulani g policy Post                  # reads allowed, writes denied until you write the rule
fornthulani g resource Post title          # resource + policy: any signed-in user may write
fornthulani g resource Post title --owned  # adds user_id: only the owner may update/delete
```

## License

MIT OR Apache-2.0
