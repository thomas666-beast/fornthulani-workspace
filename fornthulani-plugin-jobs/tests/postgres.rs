//! Needs PostgreSQL; skipped unless FORNTHULANI_TEST_POSTGRES_URL is set:
//!
//!   FORNTHULANI_TEST_POSTGRES_URL=postgres://postgres:pw@localhost/postgres \
//!     cargo test --no-default-features --features postgres --test postgres
//!
//! Runs in a throw-away schema; never touches your tables.
#![cfg(feature = "postgres")]

mod common;

use fornthulani_plugin_orm::{Executor, PgConnection};

struct DropSchema {
    admin: PgConnection,
    name: String,
}
impl Drop for DropSchema {
    fn drop(&mut self) {
        let _ = self
            .admin
            .execute_batch(&format!("DROP SCHEMA IF EXISTS {} CASCADE", self.name));
    }
}

#[test]
fn jobs_end_to_end_postgres() {
    let Ok(url) = std::env::var("FORNTHULANI_TEST_POSTGRES_URL") else {
        eprintln!("skipped: set FORNTHULANI_TEST_POSTGRES_URL to run the PostgreSQL tests");
        return;
    };
    let schema = format!("fth_jobs_{}", std::process::id());
    let admin = PgConnection::builder(&url)
        .max_connections(1)
        .connect()
        .unwrap();
    admin
        .execute_batch(&format!("CREATE SCHEMA {schema}"))
        .unwrap();
    let _guard = DropSchema {
        admin: PgConnection::builder(&url)
            .max_connections(1)
            .connect()
            .unwrap(),
        name: schema.clone(),
    };
    let conn = PgConnection::builder(&url)
        .max_connections(8)
        .search_path(&schema)
        .connect()
        .unwrap();
    common::run(conn);
}
