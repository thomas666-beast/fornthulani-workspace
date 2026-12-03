use fornthulani_plugin_jobs::{Job, JobContext, JobError};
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
