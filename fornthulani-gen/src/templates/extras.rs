//! Templates for jobs, policies and observers (apps with a database).

use super::render;

// ---------------------------------------------------------------------
// jobs
// ---------------------------------------------------------------------

pub const JOBS_MOD: &str = r#"//! Background jobs (queue + scheduler), stored in your database.
//!
//! * dispatch: `SendWelcomeEmail { user_id: 1 }.dispatch()?` (needs `use fornthulani_plugin_jobs::Job;`)
//! * run the worker: `cargo run -- queue:work` (a second process, same binary)
//! * see what is queued: `cargo run -- queue:status`, `queue:failed`, `queue:retry all`
//! * recurring tasks: `cargo run -- schedule:run` every minute (cron), `schedule:list`
//!
//! `fornthulani g job Name` creates a job and registers it below.

use fornthulani_plugin_jobs::{self as jobs, Schedule};

// fornthulani:job-mods
pub mod send_welcome_email;

/// Called at startup (server and worker). Every job type the worker may
/// receive must be registered, otherwise the worker fails it with "no handler registered".
pub fn boot(cfg: &crate::config::Config) {
    jobs::configure(cfg.jobs.clone());
    jobs::register::<send_welcome_email::SendWelcomeEmail>();
    // fornthulani:job-register
}

/// Recurring tasks, checked by `cargo run -- schedule:run`.
/// Expressions: "every minute", "every 10 minutes", "hourly", "daily",
/// "every 6 hours", or cron (UTC) like "0 3 * * *" (03:00 every day).
pub fn schedule() -> Schedule {
    Schedule::new()
    // .job("cleanup", "0 3 * * *", || cleanup::Cleanup {})
}
"#;

pub const JOB_SEND_WELCOME: &str = r#"use fornthulani_plugin_jobs::{Job, JobContext, JobError};
use fornthulani_plugin_orm::Model;
use serde::{Deserialize, Serialize};

use crate::models::user::User;

/// Example job, queued by `UserObserver::created` whenever a user is created
/// (try `cargo run -- migrate:fresh --seed`, then `cargo run -- queue:work --once`).
///
/// The payload is stored as JSON in the `jobs` table: keep it small (ids,
/// not whole models) and never put secrets or passwords in it.
#[derive(Debug, Serialize, Deserialize)]
pub struct SendWelcomeEmail {
    pub user_id: i64,
}

impl Job for SendWelcomeEmail {
    /// Stored with every queued job: never rename it while jobs are queued.
    const NAME: &'static str = "send_welcome_email";
    const QUEUE: &'static str = "mail";
    const MAX_ATTEMPTS: u32 = 5;

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        // A database error is retried with backoff.
        let user = User::find_or_fail(self.user_id)?;
        // Replace this with your mailer. Return `Err(JobError::retry(e))` for
        // a temporary problem, `Err(JobError::permanent(msg))` to give up.
        fornthulani_plugin_log::info!(
            "welcome email to user {} (job {}, attempt {})",
            user.id.unwrap_or(0),
            ctx.job_id,
            ctx.attempt
        );
        Ok(())
    }
}
"#;

pub fn job(pascal: &str, snake: &str) -> String {
    render(
        r#"use fornthulani_plugin_jobs::{Job, JobContext, JobError};
use serde::{Deserialize, Serialize};

/// Queue it:   `__PASCAL__ {}.dispatch()?` (with `use fornthulani_plugin_jobs::Job;`)
/// Later:      `__PASCAL__ {}.pending().delay(300).dispatch()?`
/// Run it:     `cargo run -- queue:work`
///
/// The fields are stored as JSON in the `jobs` table: keep them small
/// (ids, not whole models) and never put secrets in them.
#[derive(Debug, Serialize, Deserialize)]
pub struct __PASCAL__ {}

impl Job for __PASCAL__ {
    /// Stored with every queued job: never rename it while jobs are queued.
    const NAME: &'static str = "__SNAKE__";
    // const QUEUE: &'static str = "default";
    // const MAX_ATTEMPTS: u32 = 3;
    // const TIMEOUT_SECS: u64 = 60;
    // const TRANSACTION: bool = true; // run inside a DB transaction (use ctx.db())

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        fornthulani_plugin_log::info!("__SNAKE__ job {} (attempt {})", ctx.job_id, ctx.attempt);
        // Err(JobError::retry(e))       -> try again later (with backoff)
        // Err(JobError::permanent(msg)) -> give up, mark as failed
        Ok(())
    }
}
"#,
        &[("PASCAL", pascal), ("SNAKE", snake)],
    )
}

// ---------------------------------------------------------------------
// policies
// ---------------------------------------------------------------------

pub const POLICIES_MOD: &str = r#"//! Authorization: who may do what. Deny by default: a model without a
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

// fornthulani:policy-mods

/// Called once at startup.
pub fn register() {
    // Named abilities (gates), e.g.:
    // Gate::define("view-reports", |user: &User| user.email.ends_with("@example.com"));

    // A hook that runs before every check, e.g. super admins:
    // Gate::before(|user: &User, _ability| user.is_admin.then_some(true));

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
"#;

/// How strict a generated policy is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyMode {
    /// `g policy`: reads allowed, writes denied until you write the rule.
    Strict,
    /// `g resource`: any signed-in user may write.
    Open,
    /// `g resource --owned`: only the owner (`user_id`) may update/delete.
    Owned,
}

pub fn policy(pascal: &str, snake: &str, mode: PolicyMode) -> String {
    let (create, write, write_doc) = match mode {
        PolicyMode::Strict => (
            "Decision::deny()",
            "Decision::deny()",
            "Denied until you write the rule, e.g.\n    /// `Decision::allow_if(user.id == Some(item.user_id))`.",
        ),
        PolicyMode::Open => (
            "Decision::Allow",
            "Decision::Allow",
            "Any signed-in user. Restrict it, e.g. to the owner:\n    /// `Decision::allow_if(user.id == Some(item.user_id))`.",
        ),
        PolicyMode::Owned => (
            "Decision::Allow",
            "Decision::allow_if(user.id == Some(item.user_id))",
            "Only the owner.",
        ),
    };
    let (u, i) = if mode == PolicyMode::Owned {
        ("user", "item")
    } else {
        ("_user", "_item")
    };
    render(
        r#"use fornthulani_plugin_policy::{Ability, Decision, Policy};

use crate::models::__SNAKE__::__PASCAL__;
use crate::models::user::User;

/// Who may do what with a `__PASCAL__`. A method you remove (or never write)
/// denies with `403`. Registered in `src/policies/mod.rs`.
pub struct __PASCAL__Policy;

impl Policy<User, __PASCAL__> for __PASCAL__Policy {
    /// Runs before every method: return `Some(..)` to decide right away,
    /// e.g. `user.is_admin.then_some(Decision::Allow)`.
    fn before(&self, _user: &User, _ability: Ability) -> Option<Decision> {
        None
    }

    fn view_any(&self, _user: &User) -> Decision {
        Decision::Allow
    }

    fn view(&self, _user: &User, _item: &__PASCAL__) -> Decision {
        Decision::Allow
    }

    fn create(&self, _user: &User) -> Decision {
        __CREATE__
    }

    /// __WRITE_DOC__
    fn update(&self, __U__: &User, __I__: &__PASCAL__) -> Decision {
        __WRITE__
    }

    /// __WRITE_DOC__
    fn delete(&self, __U__: &User, __I__: &__PASCAL__) -> Decision {
        __WRITE__
    }

    // restore, force_delete: not written, so denied.
    // Use `Decision::DenyAsNotFound` to answer 404 and hide that a record exists.
}
"#,
        &[
            ("PASCAL", pascal),
            ("SNAKE", snake),
            ("CREATE", create),
            ("WRITE_DOC", write_doc),
            ("WRITE", write),
            ("U", u),
            ("I", i),
        ],
    )
    // A policy for `User` itself: import it once.
    .replace(
        "use crate::models::user::User;\nuse crate::models::user::User;\n",
        "use crate::models::user::User;\n",
    )
}

// ---------------------------------------------------------------------
// observers
// ---------------------------------------------------------------------

pub const OBSERVERS_MOD: &str = r#"//! Model observers: code that runs when a model is created, updated,
//! deleted, ... (Laravel's `Model::observe`).
//!
//! `fornthulani g observer Post` creates one and registers it below.

use fornthulani_plugin_orm::Model;

// fornthulani:observer-mods
pub mod user_observer;

/// Called once at startup (server and worker), before the first query.
pub fn register() {
    crate::models::user::User::observe(user_observer::UserObserver);
    // fornthulani:observer-register
}
"#;

pub const USER_OBSERVER: &str = r#"use fornthulani_plugin_jobs::Job;
use fornthulani_plugin_orm::{Executor, ModelObserver, OrmResult};

use crate::jobs::send_welcome_email::SendWelcomeEmail;
use crate::models::user::User;

pub struct UserObserver;

impl ModelObserver<User> for UserObserver {
    /// After INSERT. The job is queued with `dispatch_on(ex)`, on the
    /// connection doing the write: inside `Db::transaction` it commits or
    /// rolls back together with the new user.
    fn created(&self, user: &User, ex: &dyn Executor) -> OrmResult<()> {
        if let Some(id) = user.id {
            SendWelcomeEmail { user_id: id }.dispatch_on(ex)?;
        }
        Ok(())
    }
}
"#;

pub fn observer(pascal: &str, snake: &str) -> String {
    render(
        r#"use fornthulani_plugin_orm::{Executor, ModelObserver, OrmResult};
use serde_json::{Map, Value};

use crate::models::__SNAKE__::__PASCAL__;

/// Reacts to `__PASCAL__` events. Order (as in Laravel):
///
/// * create:  saving -> creating -> INSERT -> created -> saved
/// * update:  saving -> updating -> UPDATE -> updated -> saved
/// * delete:  deleting -> DELETE -> deleted
/// * restore: restoring -> UPDATE -> restored (soft deletes)
///
/// Return `Err(..)` from a hook to cancel the write (in a transaction,
/// everything is rolled back). `ex` is the connection doing the write: use
/// it for related writes and `job.dispatch_on(ex)` so they commit together.
/// Remove the hooks you do not need.
pub struct __PASCAL__Observer;

impl ModelObserver<__PASCAL__> for __PASCAL__Observer {
    /// Before INSERT: `attrs` can still be changed (e.g. set a slug).
    fn creating(&self, _attrs: &mut Map<String, Value>, _ex: &dyn Executor) -> OrmResult<()> {
        Ok(())
    }

    /// After INSERT ("on create").
    fn created(&self, _item: &__PASCAL__, _ex: &dyn Executor) -> OrmResult<()> {
        Ok(())
    }

    /// Before UPDATE: `changes` are the columns about to be written.
    fn updating(
        &self,
        _item: &__PASCAL__,
        _changes: &mut Map<String, Value>,
        _ex: &dyn Executor,
    ) -> OrmResult<()> {
        Ok(())
    }

    /// After UPDATE ("on update").
    fn updated(&self, _item: &__PASCAL__, _ex: &dyn Executor) -> OrmResult<()> {
        Ok(())
    }

    /// Before DELETE.
    fn deleting(&self, _item: &__PASCAL__, _ex: &dyn Executor) -> OrmResult<()> {
        Ok(())
    }

    /// After DELETE ("on delete").
    fn deleted(&self, _item: &__PASCAL__, _ex: &dyn Executor) -> OrmResult<()> {
        Ok(())
    }

    // Also available: saving, saved, restoring, restored.
}
"#,
        &[("PASCAL", pascal), ("SNAKE", snake)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_have_no_placeholders_left() {
        for s in [
            job("SendInvoice", "send_invoice"),
            policy("Post", "post", PolicyMode::Strict),
            policy("Post", "post", PolicyMode::Open),
            policy("Post", "post", PolicyMode::Owned),
            observer("Post", "post"),
        ] {
            assert!(!s.contains("__"), "{s}");
        }
        assert!(
            policy("Post", "post", PolicyMode::Owned).contains("user.id == Some(item.user_id)")
        );
        assert!(policy("Post", "post", PolicyMode::Strict).contains("Decision::deny()"));
        assert_eq!(
            policy("User", "user", PolicyMode::Strict)
                .matches("use crate::models::user::User;")
                .count(),
            1
        );
        assert!(
            job("SendInvoice", "send_invoice")
                .contains("const NAME: &'static str = \"send_invoice\";")
        );
    }
}
