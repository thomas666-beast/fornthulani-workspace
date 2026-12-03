//! Seed data (`cargo run -- db:seed`, or `migrate --seed`).

use fornthulani_plugin_auth::prelude::PasswordHasher;
use fornthulani_plugin_orm::{Executor, Model, OrmError, OrmResult, Query, Seeder, is_production};
use serde_json::json;

use crate::models::user::User;

pub fn all() -> Vec<Box<dyn Seeder>> {
    vec![Box::new(DemoUserSeeder)]
}

/// A login for local testing. Never runs in production: a well-known
/// password on a live server is an open door.
pub struct DemoUserSeeder;

impl Seeder for DemoUserSeeder {
    fn run(&self, db: &dyn Executor) -> OrmResult<()> {
        if is_production() || crate::config::get().server.production {
            return Err(OrmError::Invalid(
                "DemoUserSeeder is for development only (APP_ENV=production)".into(),
            ));
        }
        if Query::new(User::TABLE)
            .where_eq("email", "demo@example.com")
            .exists_on(db)?
        {
            return Ok(());
        }
        let phc = PasswordHasher::new()
            .hash("hunter2hunter2")
            .map_err(|e| OrmError::Db(format!("hash: {e}")))?;
        User::create_on(db, &json!({ "email": "demo@example.com", "password_hash": phc }))?;
        Ok(())
    }
}
