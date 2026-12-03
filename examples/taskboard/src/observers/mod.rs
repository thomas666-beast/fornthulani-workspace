//! Model observers: code that runs when a model is created, updated,
//! deleted, ... (Laravel's `Model::observe`).
//!
//! `fornthulani g observer Post` creates one and registers it below.

use fornthulani_plugin_orm::Model;

pub mod task_observer;
// fornthulani:observer-mods
pub mod user_observer;

/// Called once at startup (server and worker), before the first query.
pub fn register() {
    crate::models::user::User::observe(user_observer::UserObserver);
    crate::models::task::Task::observe(task_observer::TaskObserver);
    // fornthulani:observer-register
}
