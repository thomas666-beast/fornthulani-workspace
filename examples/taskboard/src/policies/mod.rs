//! Authorization: who may do what. Deny by default: a model without a
//! policy, an ability that is not defined, or a policy method you did not
//! write all answer `403 Forbidden`.
//!
//! In a controller:
//!
//! ```ignore
//! let user = policies::authorize(req, Ability::Update, &post)?;            // 401 / 403
//! let user = policies::authorize_class::<Post>(req, Ability::Create)?;
//! ```
//!
//! On a route (named gates, defined in `register`):
//!
//! ```ignore
//! router.get("/reports", reports::index).with(auth::required()).with(policies::can("view-reports"));
//! ```
//!
//! `fornthulani g policy Post` creates a policy and registers it below.

use fornthulani::{Request, ThulaniError};
use fornthulani_plugin_policy::{Ability, Can, Gate};

use crate::models::user::User;

pub mod project_policy;
pub mod task_policy;
// fornthulani:policy-mods

/// Called once at startup.
pub fn register() {
    // Named abilities (gates), e.g.:
    // Gate::define("view-reports", |user: &User| user.email.ends_with("@example.com"));

    // A hook that runs before every check, e.g. super admins:
    // Gate::before(|user: &User, _ability| user.is_admin.then_some(true));

    Gate::policy(project_policy::ProjectPolicy);
    Gate::policy(task_policy::TaskPolicy);
    // fornthulani:policy-register
}

/// Check `ability` on `model` for the signed-in user. Returns the user.
/// `401` without a valid token, `403` (or `404`) when denied.
#[allow(dead_code)]
pub fn authorize<M: 'static>(
    req: &Request,
    ability: Ability,
    model: &M,
) -> Result<User, ThulaniError> {
    let user = crate::plugins::auth::user(req)?;
    Gate::authorize(&user, ability, model)?;
    Ok(user)
}

/// `authorize` for abilities without a model instance (`ViewAny`, `Create`).
#[allow(dead_code)]
pub fn authorize_class<M: 'static>(req: &Request, ability: Ability) -> Result<User, ThulaniError> {
    let user = crate::plugins::auth::user(req)?;
    Gate::authorize_class::<User, M>(&user, ability)?;
    Ok(user)
}

/// Route middleware for a named gate. Put it after `auth::required()`.
#[allow(dead_code)]
pub fn can(ability: &str) -> Can<User> {
    Can::new(ability, crate::plugins::auth::user)
}
