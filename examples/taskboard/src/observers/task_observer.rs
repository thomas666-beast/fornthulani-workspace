use fornthulani_plugin_jobs::Job;
use fornthulani_plugin_orm::{Executor, ModelObserver, OrmResult};
use serde_json::{Map, Value};

use crate::jobs::send_task_reminder::SendTaskReminder;
use crate::models::task::Task;

/// Reacts to `Task` events (registered in `src/observers/mod.rs`).
pub struct TaskObserver;

impl ModelObserver<Task> for TaskObserver {
    /// Before INSERT: tidy the title before it is stored.
    fn creating(&self, attrs: &mut Map<String, Value>, _ex: &dyn Executor) -> OrmResult<()> {
        if let Some(Value::String(title)) = attrs.get_mut("title") {
            *title = title.trim().to_string();
        }
        Ok(())
    }

    /// After INSERT: a task with a due date gets a reminder job.
    /// `dispatch_on(ex)` puts the job in the same transaction as the task.
    fn created(&self, item: &Task, ex: &dyn Executor) -> OrmResult<()> {
        if let (Some(id), Some(_)) = (item.id, &item.due_on) {
            SendTaskReminder { task_id: id }.dispatch_on(ex)?;
        }
        fornthulani_plugin_log::info!("task {:?} created in project {}", item.id, item.project_id);
        Ok(())
    }

    /// After UPDATE: log when a task is completed.
    fn updated(&self, item: &Task, _ex: &dyn Executor) -> OrmResult<()> {
        if item.done {
            fornthulani_plugin_log::info!("task {:?} is done", item.id);
        }
        Ok(())
    }
}
