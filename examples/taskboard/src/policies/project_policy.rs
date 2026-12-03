use fornthulani_plugin_policy::{Ability, Decision, Policy};

use crate::models::project::Project;
use crate::models::user::User;

/// Who may do what with a `Project`. A method you remove (or never write)
/// denies with `403`. Registered in `src/policies/mod.rs`.
pub struct ProjectPolicy;

impl Policy<User, Project> for ProjectPolicy {
    /// Runs before every method: return `Some(..)` to decide right away,
    /// e.g. `user.is_admin.then_some(Decision::Allow)`.
    fn before(&self, _user: &User, _ability: Ability) -> Option<Decision> {
        None
    }

    fn view_any(&self, _user: &User) -> Decision {
        Decision::Allow
    }

    fn view(&self, _user: &User, _item: &Project) -> Decision {
        Decision::Allow
    }

    fn create(&self, _user: &User) -> Decision {
        Decision::Allow
    }

    /// Only the owner.
    fn update(&self, user: &User, item: &Project) -> Decision {
        Decision::allow_if(user.id == Some(item.user_id))
    }

    /// Only the owner.
    fn delete(&self, user: &User, item: &Project) -> Decision {
        Decision::allow_if(user.id == Some(item.user_id))
    }

    // restore, force_delete: not written, so denied.
    // Use `Decision::DenyAsNotFound` to answer 404 and hide that a record exists.
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: i64) -> User {
        User {
            id: Some(id),
            email: format!("u{id}@example.com"),
            password_hash: String::new(),
            created_at: None,
            updated_at: None,
        }
    }

    fn project(owner: i64) -> Project {
        Project {
            id: Some(1),
            user_id: owner,
            name: "Demo".into(),
            description: None,
            archived: false,
            created_at: None,
            updated_at: None,
            tasks: None,
            tasks_count: None,
        }
    }

    #[test]
    fn only_the_owner_can_change_a_project() {
        assert!(ProjectPolicy.update(&user(1), &project(1)).is_allowed());
        assert!(!ProjectPolicy.update(&user(2), &project(1)).is_allowed());
        assert!(!ProjectPolicy.delete(&user(2), &project(1)).is_allowed());
    }

    #[test]
    fn force_delete_is_never_allowed() {
        assert!(!ProjectPolicy.force_delete(&user(1), &project(1)).is_allowed());
    }
}
