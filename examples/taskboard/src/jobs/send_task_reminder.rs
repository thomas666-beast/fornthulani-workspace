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
