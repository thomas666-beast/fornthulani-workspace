//! Laravel-style authorization for fornthulani: **Gates** (named abilities)
//! and **Policies** (one struct per model with `view`, `update`, ...).
//!
//! Security first: everything is **denied by default**. An ability that was
//! never defined, a model without a policy, or a policy method you did not
//! implement all answer `403 Forbidden`.
//!
//! ```no_run
//! use fornthulani_plugin_policy::{Ability, Decision, Gate, Policy};
//!
//! struct User { id: i64, is_admin: bool }
//! struct Post { user_id: i64 }
//!
//! struct PostPolicy;
//! impl Policy<User, Post> for PostPolicy {
//!     // admins may do everything
//!     fn before(&self, user: &User, _: Ability) -> Option<Decision> {
//!         user.is_admin.then_some(Decision::Allow)
//!     }
//!     fn view_any(&self, _: &User) -> Decision { Decision::Allow }
//!     fn view(&self, _: &User, _: &Post) -> Decision { Decision::Allow }
//!     fn create(&self, _: &User) -> Decision { Decision::Allow }
//!     fn update(&self, user: &User, post: &Post) -> Decision {
//!         Decision::allow_if(user.id == post.user_id)
//!     }
//!     // delete, restore, force_delete: not implemented -> denied
//! }
//!
//! Gate::policy(PostPolicy);
//! Gate::define("view-reports", |u: &User| u.is_admin);
//!
//! # fn handler(user: &User, post: &Post) -> Result<(), fornthulani::ThulaniError> {
//! Gate::authorize(user, Ability::Update, post)?;      // 403 if not allowed
//! Gate::authorize_class::<User, Post>(user, Ability::Create)?;
//! Gate::check(user, "view-reports")?;
//! # Ok(()) }
//! ```

use fornthulani::{Middleware, Request, Response, ThulaniError};
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, RwLock};

/// The standard resource abilities (Laravel's policy methods).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ability {
    ViewAny,
    View,
    Create,
    Update,
    Delete,
    Restore,
    ForceDelete,
}

impl Ability {
    pub fn name(self) -> &'static str {
        match self {
            Ability::ViewAny => "view_any",
            Ability::View => "view",
            Ability::Create => "create",
            Ability::Update => "update",
            Ability::Delete => "delete",
            Ability::Restore => "restore",
            Ability::ForceDelete => "force_delete",
        }
    }

    /// Abilities that do not need a model instance (`view_any`, `create`).
    pub fn is_class_level(self) -> bool {
        matches!(self, Ability::ViewAny | Ability::Create)
    }
}

impl fmt::Display for Ability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The answer of a gate or policy method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// `403 Forbidden`, with an optional message for the client.
    Deny(Option<String>),
    /// `404 Not Found`: hide that the resource exists at all
    /// (Laravel's `denyAsNotFound`). Good for private resources.
    DenyAsNotFound,
}

impl Decision {
    pub fn allow_if(condition: bool) -> Self {
        if condition {
            Decision::Allow
        } else {
            Decision::deny()
        }
    }
    pub fn deny() -> Self {
        Decision::Deny(None)
    }
    pub fn deny_with(message: impl Into<String>) -> Self {
        Decision::Deny(Some(message.into()))
    }
    pub fn is_allowed(&self) -> bool {
        matches!(self, Decision::Allow)
    }
    /// `Ok(())` when allowed, otherwise `403` (or `404` for `DenyAsNotFound`).
    pub fn into_result(self) -> Result<(), ThulaniError> {
        match self {
            Decision::Allow => Ok(()),
            Decision::Deny(None) => Err(ThulaniError::Forbidden(
                "This action is unauthorized.".into(),
            )),
            Decision::Deny(Some(m)) => Err(ThulaniError::Forbidden(m)),
            Decision::DenyAsNotFound => Err(ThulaniError::NotFound("not found".into())),
        }
    }
}

impl From<bool> for Decision {
    fn from(b: bool) -> Self {
        Decision::allow_if(b)
    }
}

/// Authorization rules for model `M`, checked against the user type `U`.
/// Every method you do not implement **denies**.
#[allow(unused_variables)]
pub trait Policy<U, M>: Send + Sync + 'static {
    /// Runs before every method. Return `Some(..)` to decide right away
    /// (e.g. allow admins), `None` to continue with the method.
    fn before(&self, user: &U, ability: Ability) -> Option<Decision> {
        None
    }
    fn view_any(&self, user: &U) -> Decision {
        Decision::deny()
    }
    fn view(&self, user: &U, model: &M) -> Decision {
        Decision::deny()
    }
    fn create(&self, user: &U) -> Decision {
        Decision::deny()
    }
    fn update(&self, user: &U, model: &M) -> Decision {
        Decision::deny()
    }
    fn delete(&self, user: &U, model: &M) -> Decision {
        Decision::deny()
    }
    fn restore(&self, user: &U, model: &M) -> Decision {
        Decision::deny()
    }
    fn force_delete(&self, user: &U, model: &M) -> Decision {
        Decision::deny()
    }
}

type Erased = Arc<dyn Any + Send + Sync>;
type GateFn<U> = Arc<dyn Fn(&U) -> Decision + Send + Sync>;
type GateForFn<U, M> = Arc<dyn Fn(&U, &M) -> Decision + Send + Sync>;
type BeforeFn<U> = Arc<dyn Fn(&U, &str) -> Option<bool> + Send + Sync>;

#[derive(Default)]
struct Registry {
    policies: HashMap<(TypeId, TypeId), Erased>,
    gates: HashMap<(TypeId, String), Erased>,
    gates_for: HashMap<(TypeId, TypeId, String), Erased>,
    befores: HashMap<TypeId, Vec<Erased>>,
}

static REGISTRY: LazyLock<RwLock<Registry>> = LazyLock::new(|| RwLock::new(Registry::default()));

fn read() -> std::sync::RwLockReadGuard<'static, Registry> {
    REGISTRY.read().unwrap_or_else(|e| e.into_inner())
}
fn write() -> std::sync::RwLockWriteGuard<'static, Registry> {
    REGISTRY.write().unwrap_or_else(|e| e.into_inner())
}

/// The global authorization registry. Register at startup, check in
/// controllers.
pub struct Gate;

impl Gate {
    // ---- registration -------------------------------------------------

    /// Register the policy for model `M` (replaces an earlier one).
    pub fn policy<U: 'static, M: 'static>(policy: impl Policy<U, M>) {
        let p: Arc<dyn Policy<U, M>> = Arc::new(policy);
        write()
            .policies
            .insert((TypeId::of::<U>(), TypeId::of::<M>()), Arc::new(p));
    }

    /// Define a named ability without a model, e.g. `"view-reports"`.
    /// The closure may return `bool` or [`Decision`].
    pub fn define<U: 'static, D: Into<Decision>>(
        name: &str,
        f: impl Fn(&U) -> D + Send + Sync + 'static,
    ) {
        let g: GateFn<U> = Arc::new(move |u| f(u).into());
        write()
            .gates
            .insert((TypeId::of::<U>(), name.to_string()), Arc::new(g));
    }

    /// Define a named ability on a model, e.g. `"publish"` on `Post`.
    pub fn define_for<U: 'static, M: 'static, D: Into<Decision>>(
        name: &str,
        f: impl Fn(&U, &M) -> D + Send + Sync + 'static,
    ) {
        let g: GateForFn<U, M> = Arc::new(move |u, m| f(u, m).into());
        write().gates_for.insert(
            (TypeId::of::<U>(), TypeId::of::<M>(), name.to_string()),
            Arc::new(g),
        );
    }

    /// A hook that runs before **every** check for user type `U`
    /// (gates and policies). Return `Some(true)` / `Some(false)` to decide,
    /// `None` to continue. Typical use: super admins.
    pub fn before<U: 'static>(f: impl Fn(&U, &str) -> Option<bool> + Send + Sync + 'static) {
        let b: BeforeFn<U> = Arc::new(f);
        write()
            .befores
            .entry(TypeId::of::<U>())
            .or_default()
            .push(Arc::new(b));
    }

    /// Remove every policy, gate and hook (for tests).
    pub fn forget() {
        *write() = Registry::default();
    }

    /// Is a policy registered for `M`?
    pub fn has_policy<U: 'static, M: 'static>() -> bool {
        read()
            .policies
            .contains_key(&(TypeId::of::<U>(), TypeId::of::<M>()))
    }

    // ---- checks ---------------------------------------------------------

    fn run_before<U: 'static>(user: &U, ability: &str) -> Option<Decision> {
        let hooks: Vec<BeforeFn<U>> = read()
            .befores
            .get(&TypeId::of::<U>())
            .map(|v| {
                v.iter()
                    .filter_map(|b| b.downcast_ref::<BeforeFn<U>>().cloned())
                    .collect()
            })
            .unwrap_or_default();
        hooks
            .iter()
            .find_map(|h| h(user, ability))
            .map(Decision::from)
    }

    fn find_policy<U: 'static, M: 'static>() -> Option<Arc<dyn Policy<U, M>>> {
        read()
            .policies
            .get(&(TypeId::of::<U>(), TypeId::of::<M>()))
            .and_then(|p| p.downcast_ref::<Arc<dyn Policy<U, M>>>().cloned())
    }

    /// The decision for an ability on a model instance.
    pub fn inspect<U: 'static, M: 'static>(user: &U, ability: Ability, model: &M) -> Decision {
        Self::decide(user, ability, Some(model))
    }

    /// The decision for a class-level ability (`ViewAny`, `Create`).
    /// Instance abilities (`Update`, ...) without a model are denied.
    pub fn inspect_class<U: 'static, M: 'static>(user: &U, ability: Ability) -> Decision {
        Self::decide::<U, M>(user, ability, None)
    }

    fn decide<U: 'static, M: 'static>(user: &U, ability: Ability, model: Option<&M>) -> Decision {
        if let Some(d) = Self::run_before(user, ability.name()) {
            return d;
        }
        let Some(policy) = Self::find_policy::<U, M>() else {
            return Decision::deny(); // no policy: deny by default
        };
        if let Some(d) = policy.before(user, ability) {
            return d;
        }
        match (ability, model) {
            (Ability::ViewAny, _) => policy.view_any(user),
            (Ability::Create, _) => policy.create(user),
            (Ability::View, Some(m)) => policy.view(user, m),
            (Ability::Update, Some(m)) => policy.update(user, m),
            (Ability::Delete, Some(m)) => policy.delete(user, m),
            (Ability::Restore, Some(m)) => policy.restore(user, m),
            (Ability::ForceDelete, Some(m)) => policy.force_delete(user, m),
            (_, None) => Decision::deny(),
        }
    }

    pub fn allows<U: 'static, M: 'static>(user: &U, ability: Ability, model: &M) -> bool {
        Self::inspect(user, ability, model).is_allowed()
    }
    pub fn denies<U: 'static, M: 'static>(user: &U, ability: Ability, model: &M) -> bool {
        !Self::allows(user, ability, model)
    }

    /// `Ok(())` or `403` / `404`. Use with `?` in a controller.
    pub fn authorize<U: 'static, M: 'static>(
        user: &U,
        ability: Ability,
        model: &M,
    ) -> Result<(), ThulaniError> {
        Self::inspect(user, ability, model).into_result()
    }

    /// `authorize` for `ViewAny` / `Create`, which have no model instance:
    /// `Gate::authorize_class::<User, Post>(&user, Ability::Create)?`.
    pub fn authorize_class<U: 'static, M: 'static>(
        user: &U,
        ability: Ability,
    ) -> Result<(), ThulaniError> {
        Self::inspect_class::<U, M>(user, ability).into_result()
    }

    /// The decision for a named gate (see [`Gate::define`]).
    pub fn inspect_gate<U: 'static>(user: &U, name: &str) -> Decision {
        if let Some(d) = Self::run_before(user, name) {
            return d;
        }
        let gate = read()
            .gates
            .get(&(TypeId::of::<U>(), name.to_string()))
            .and_then(|g| g.downcast_ref::<GateFn<U>>().cloned());
        match gate {
            Some(g) => g(user),
            None => Decision::deny(), // unknown ability: deny
        }
    }

    /// The decision for a named gate on a model (see [`Gate::define_for`]).
    pub fn inspect_gate_for<U: 'static, M: 'static>(user: &U, name: &str, model: &M) -> Decision {
        if let Some(d) = Self::run_before(user, name) {
            return d;
        }
        let gate = read()
            .gates_for
            .get(&(TypeId::of::<U>(), TypeId::of::<M>(), name.to_string()))
            .and_then(|g| g.downcast_ref::<GateForFn<U, M>>().cloned());
        match gate {
            Some(g) => g(user, model),
            None => Decision::deny(),
        }
    }

    pub fn can<U: 'static>(user: &U, name: &str) -> bool {
        Self::inspect_gate(user, name).is_allowed()
    }
    pub fn can_for<U: 'static, M: 'static>(user: &U, name: &str, model: &M) -> bool {
        Self::inspect_gate_for(user, name, model).is_allowed()
    }
    /// `Ok(())` or `403` for a named gate.
    pub fn check<U: 'static>(user: &U, name: &str) -> Result<(), ThulaniError> {
        Self::inspect_gate(user, name).into_result()
    }
    pub fn check_for<U: 'static, M: 'static>(
        user: &U,
        name: &str,
        model: &M,
    ) -> Result<(), ThulaniError> {
        Self::inspect_gate_for(user, name, model).into_result()
    }
}

type Resolver<U> = Arc<dyn Fn(&Request) -> Result<U, ThulaniError> + Send + Sync>;

/// Route middleware that checks a named gate before the handler runs
/// (Laravel's `->can('ability')`). `resolve` loads the current user from
/// the request and should return `401` when there is none.
///
/// ```ignore
/// router.get("/reports", reports::index)
///     .with(auth::required())
///     .with(Can::new("view-reports", auth::user));
/// ```
pub struct Can<U> {
    ability: String,
    resolve: Resolver<U>,
}

impl<U: 'static> Can<U> {
    pub fn new(
        ability: &str,
        resolve: impl Fn(&Request) -> Result<U, ThulaniError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            ability: ability.to_string(),
            resolve: Arc::new(resolve),
        }
    }
}

impl<U: Send + Sync + 'static> Middleware for Can<U> {
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        let user = (self.resolve)(req)?;
        Gate::check(&user, &self.ability)?;
        Ok(None)
    }
}

pub mod prelude {
    pub use crate::{Ability, Can, Decision, Gate, Policy};
}
