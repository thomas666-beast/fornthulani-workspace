//! Needs MySQL 8+ / MariaDB 10.5+; skipped unless FORNTHULANI_TEST_MYSQL_URL is set:
//!
//!   FORNTHULANI_TEST_MYSQL_URL=mysql://root:pw@localhost/mysql \
//!     cargo test --no-default-features --features mysql --test mysql
//!
//! Runs in a throw-away database (the user needs CREATE / DROP DATABASE);
//! never touches your tables.
#![cfg(feature = "mysql")]

mod common;

use fornthulani_plugin_orm::{Executor, MysqlConnection};

struct DropDb {
    admin: MysqlConnection,
    name: String,
}
impl Drop for DropDb {
    fn drop(&mut self) {
        let _ = self
            .admin
            .execute_batch(&format!("DROP DATABASE IF EXISTS {}", self.name));
    }
}

/// Same URL, other database (keeps `?params`).
fn with_db(url: &str, db: &str) -> String {
    let (base, query) = match url.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (url, None),
    };
    let head = base.rsplit_once('/').map(|(h, _)| h).unwrap_or(base);
    match query {
        Some(q) => format!("{head}/{db}?{q}"),
        None => format!("{head}/{db}"),
    }
}

#[test]
fn jobs_end_to_end_mysql() {
    let Ok(url) = std::env::var("FORNTHULANI_TEST_MYSQL_URL") else {
        eprintln!("skipped: set FORNTHULANI_TEST_MYSQL_URL to run the MySQL tests");
        return;
    };
    let db = format!("fth_jobs_{}", std::process::id());
    let admin = MysqlConnection::builder(&url)
        .max_connections(1)
        .connect()
        .unwrap();
    admin
        .execute_batch(&format!(
            "CREATE DATABASE {db} CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"
        ))
        .unwrap();
    let _guard = DropDb {
        admin,
        name: db.clone(),
    };
    let conn = MysqlConnection::builder(&with_db(&url, &db))
        .max_connections(8)
        .connect()
        .unwrap();
    common::run(conn);
}
