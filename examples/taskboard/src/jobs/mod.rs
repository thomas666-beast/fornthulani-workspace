//! Background jobs (queue + scheduler), stored in your database.
//!
//! * dispatch: `SendWelcomeEmail { user_id: 1 }.dispatch()?` (needs `use fornthulani_plugin_jobs::Job;`)
//! * run the worker: `cargo run -- queue:work` (a second process, same binary)
//! * see what is queued: `cargo run -- queue:status`, `queue:failed`, `queue:retry all`
//! * recurring tasks: `cargo run -- schedule:run` every minute (cron), `schedule:list`
//!
//! `fornthulani g job Name` creates a job and registers it below.

use fornthulani_plugin_jobs::{self as jobs, Schedule};

pub mod send_task_reminder;
pub mod remind_overdue_tasks;
// fornthulani:job-mods
pub mod send_welcome_email;

/// Called at startup (server and worker). Every job type the worker may
/// receive must be registered, otherwise the worker fails it with "no handler registered".
pub fn boot(cfg: &crate::config::Config) {
    jobs::configure(cfg.jobs.clone());
    jobs::register::<send_welcome_email::SendWelcomeEmail>();
    jobs::register::<send_task_reminder::SendTaskReminder>();
    jobs::register::<remind_overdue_tasks::RemindOverdueTasks>();
    // fornthulani:job-register
}

/// Recurring tasks, checked by `cargo run -- schedule:run`.
/// Expressions: "every minute", "every 10 minutes", "hourly", "daily",
/// "every 6 hours", or cron (UTC) like "0 3 * * *" (03:00 every day).
pub fn schedule() -> Schedule {
    Schedule::new()
        // 08:00 UTC every day
        .job("overdue-reminders", "0 8 * * *", || remind_overdue_tasks::RemindOverdueTasks {})
}
