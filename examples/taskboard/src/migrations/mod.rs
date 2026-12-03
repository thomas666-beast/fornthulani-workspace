use fornthulani_plugin_orm::{Migration, Migrator};

pub mod m20261118104437_create_projects_table;
pub mod m20261118104438_create_tasks_table;
// fornthulani:migration-mods
pub mod m20260101000001_create_users_table;

pub fn all() -> Vec<Migration> {
    let mut all = vec![
        Migration::new("20261118104437_create_projects_table", m20261118104437_create_projects_table::up, m20261118104437_create_projects_table::down),
        Migration::new("20261118104438_create_tasks_table", m20261118104438_create_tasks_table::up, m20261118104438_create_tasks_table::down),
        // fornthulani:migration-list
        Migration::new(
            "20260101000001_create_users_table",
            m20260101000001_create_users_table::up,
            m20260101000001_create_users_table::down,
        ),
    ];
    // tables for background jobs (`jobs`, `job_batches`)
    all.extend(fornthulani_plugin_jobs::migrations());
    all
}

/// Migrations + seeders, for `cargo run -- migrate --seed` / `db:seed`.
pub fn migrator() -> Migrator {
    Migrator::new(all()).seeders(crate::seeders::all())
}
