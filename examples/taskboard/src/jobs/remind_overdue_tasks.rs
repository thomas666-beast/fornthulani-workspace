use fornthulani_plugin_jobs::{Job, JobContext, JobError};
use fornthulani_plugin_orm::Model;
use serde::{Deserialize, Serialize};

use crate::jobs::send_task_reminder::SendTaskReminder;
use crate::models::task::Task;

/// Every morning (see `schedule()` in `src/jobs/mod.rs`): queue a reminder
/// for each open task whose due date has passed.
#[derive(Debug, Serialize, Deserialize)]
pub struct RemindOverdueTasks {}

impl Job for RemindOverdueTasks {
    const NAME: &'static str = "remind_overdue_tasks";

    fn run(&self, _ctx: &JobContext<'_>) -> Result<(), JobError> {
        let today = &fornthulani_plugin_orm::now_iso()[..10]; // YYYY-MM-DD (UTC)
        let overdue = Task::query()
            .where_eq("done", false)
            .where_not_null("due_on")
            .where_("due_on", "<", today)
            .get()?;
        for task in overdue {
            if let Some(id) = task.id {
                SendTaskReminder { task_id: id }.dispatch()?;
            }
        }
        Ok(())
    }
}
