use crate::config::Config;
use fornthulani_plugin_orm::{Db, OrmError, OrmResult, SqliteConnection};
#[allow(unused_imports)]
use std::time::Duration;

/// Open the connection pool described by `[database]` / `DATABASE_URL`.
pub fn connect(cfg: &Config) -> OrmResult<()> {
    let db = &cfg.database;
    if db.driver != "sqlite" {
        return Err(OrmError::Invalid(format!(
            "this app was built for `sqlite`, but the config says `{}`: \
             enable that feature of fornthulani-plugin-orm in Cargo.toml and update src/db.rs",
            db.driver
        )));
    }
    if db.url.is_empty() {
        return Err(OrmError::Invalid("DATABASE_URL is not set (see .env)".into()));
    }
    Db::set(SqliteConnection::open(&db.url)?);
    fornthulani_plugin_orm::register_validation_rules();
    Ok(())
}
