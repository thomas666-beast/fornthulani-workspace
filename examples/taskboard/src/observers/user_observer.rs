use fornthulani_plugin_jobs::Job;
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
