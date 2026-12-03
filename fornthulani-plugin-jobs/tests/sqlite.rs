mod common;

use fornthulani_plugin_orm::SqliteConnection;

#[test]
fn jobs_end_to_end_sqlite() {
    common::run(SqliteConnection::open_in_memory().unwrap());
}
