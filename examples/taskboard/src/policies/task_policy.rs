use fornthulani_plugin_orm::Model;
use fornthulani_plugin_policy::{Ability, Decision, Policy};

use crate::models::project::Project;

use crate::models::task::Task;
use crate::models::user::User;

/// Who may do what with a `Task`. A method you remove (or never write)
/// denies with `403`. Registered in `src/policies/mod.rs`.
pub struct TaskPolicy;

impl Policy<User, Task> for TaskPolicy {
    /// Runs before every method: return `Some(..)` to decide right away,
    /// e.g. `user.is_admin.then_some(Decision::Allow)`.
    fn before(&self, _user: &User, _ability: Ability) -> Option<Decision> {
        None
    }

    fn view_any(&self, _user: &User) -> Decision {
        Decision::Allow
    }

    fn view(&self, _user: &User, _item: &Task) -> Decision {
        Decision::Allow
    }

    fn create(&self, _user: &User) -> Decision {
        Decision::Allow
    }

    /// Only the owner of the task's project.
    fn update(&self, user: &User, item: &Task) -> Decision {
        owns_project(user, item.project_id)
    }

    /// Only the owner of the task's project.
    fn delete(&self, user: &User, item: &Task) -> Decision {
        owns_project(user, item.project_id)
    }

    // restore, force_delete: not written, so denied.
    // Use `Decision::DenyAsNotFound` to answer 404 and hide that a record exists.
}

/// `Allow` when `user` owns project `project_id`. A missing project (or a
/// database error) denies: never allow by accident.
pub fn owns_project(user: &User, project_id: i64) -> Decision {
    match Project::find(project_id) {
        Ok(Some(project)) => Decision::allow_if(user.id == Some(project.user_id)),
        _ => Decision::deny(),
    }
}
