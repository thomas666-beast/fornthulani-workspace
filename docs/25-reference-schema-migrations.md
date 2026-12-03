# 25. Reference: schema and migrations

Everything you can write in a migration, and every migration command.
The guided introduction is [chapter 9](09-migrations-seeders.md); the
column types and their SQL are in [chapter 24](24-model-types.md#2-migration-columns-and-sql).

## A migration file

```sh
$ fornthulani g migration add_status_to_posts
added migration 20261118110108_add_status_to_posts
```

creates `src/migrations/m20261118110108_add_status_to_posts.rs` and
registers it in `src/migrations/mod.rs`:

```rust
use fornthulani_plugin_orm::{Executor, OrmResult, Schema};

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "posts", |t| {
        t.string("status", 20).default("draft");
        t.index(&["status"]);
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "posts", |t| {
        t.drop_index(&["status"]);
        t.drop_column("status");
    })
}
```

- `up` makes the change, `down` undoes it. Always write `down`, so
  `migrate:rollback` works.
- Migrations run in the order of their names. The timestamp prefix keeps
  them in the order you created them; the generator always gives a new
  migration a later timestamp than the existing ones.
- Each migration runs **in a transaction** (also on PostgreSQL; MySQL
  cannot roll back `CREATE` / `ALTER`, so keep MySQL migrations small).
  If it fails, nothing of it is applied.
- Never edit a migration that already ran in production. Write a new one.

The list in `src/migrations/mod.rs`:

```rust
pub fn all() -> Vec<Migration> {
    let mut all = vec![
        Migration::new("20260101000001_create_users_table", m20260101000001_create_users_table::up, m20260101000001_create_users_table::down),
        Migration::new("20261118110108_add_status_to_posts", m20261118110108_add_status_to_posts::up, m20261118110108_add_status_to_posts::down),
    ];
    all.extend(fornthulani_plugin_jobs::migrations()); // the `jobs` tables
    all
}
```

A migration that must not run in a transaction (PostgreSQL
`CREATE INDEX CONCURRENTLY`, SQLite `VACUUM`):

```rust
Migration::new("2026..._big_index", m2026..._big_index::up, m2026..._big_index::down).without_transaction(),
```

## `Schema`: tables

| Function | What it does |
|---|---|
| `Schema::create(db, "posts", \|t\| { .. })` | `CREATE TABLE` with the columns and indexes in the closure |
| `Schema::table(db, "posts", \|t\| { .. })` | change an existing table: add columns, drop / rename columns, add / drop indexes |
| `Schema::drop(db, "posts")` | `DROP TABLE` (error if it does not exist) |
| `Schema::drop_if_exists(db, "posts")` | `DROP TABLE IF EXISTS` |
| `Schema::rename(db, "posts", "articles")` | rename a table |
| `Schema::has_table(db, "posts")` | `Ok(true)` if the table exists |
| `Schema::has_column(db, "posts", "status")` | `Ok(true)` if the column exists |
| `Schema::drop_all_tables(db)` | drop everything (used by `migrate:fresh`; refused in production) |

Every table and column name is checked: only letters, digits and `_`
are accepted, so a name can never inject SQL.

## `Blueprint`: columns

| Method | Column |
|---|---|
| `t.id()` | auto-increment primary key `id` (64-bit) |
| `t.string(name, len)` | `VARCHAR(len)` |
| `t.text(name)` | long text |
| `t.integer(name)` | 32-bit integer (SQLite: 64-bit) |
| `t.big_integer(name)` | 64-bit integer |
| `t.foreign_id(name)` | 64-bit integer for a foreign key; chain `.constrained(table)` |
| `t.float(name)` | double-precision float |
| `t.decimal(name, precision, scale)` | exact decimal, e.g. `decimal("price", 12, 2)` |
| `t.boolean(name)` | boolean |
| `t.date(name)` | date |
| `t.timestamp(name)` | date and time (UTC) |
| `t.json(name)` | JSON document |
| `t.uuid(name)` | UUID |
| `t.binary(name)` | bytes |
| `t.add_column(name, ColumnType::..)` | any type by value |
| `t.timestamps()` | nullable `created_at` and `updated_at` |
| `t.soft_deletes()` | nullable `deleted_at` (for `SOFT_DELETES = true`) |
| `t.strict()` | SQLite `STRICT` table (types enforced); ignored elsewhere |

## `ColumnDef`: modifiers

Chain after a column: `t.string("email", 255).unique();`

| Modifier | Effect |
|---|---|
| `.nullable()` | allow `NULL` (every column is `NOT NULL` otherwise) |
| `.default(v)` | default value; `v` is a number, bool or string |
| `.use_current()` | default to the current timestamp |
| `.unique()` | unique index on this column |
| `.constrained("users")` | foreign key to `users.id` |
| `.references("users", "uuid")` | foreign key to another column |
| `.cascade_on_delete()` (= `.on_delete_cascade()`) | delete this row when the parent is deleted |
| `.null_on_delete()` | set to `NULL` when the parent is deleted |
| `.restrict_on_delete()` | refuse to delete the parent while rows point to it (`409 Conflict`) |

Foreign keys are enforced on all three databases (on SQLite,
fornthulani turns `PRAGMA foreign_keys` on for every connection).

## Indexes

| Method | Index |
|---|---|
| `t.index(&["user_id"])` | index named `idx_<table>_<cols>` |
| `t.index(&["user_id", "created_at"])` | composite index |
| `t.add_index(&[..])` | same as `index` (reads better in `Schema::table`) |
| `t.index_named("posts_by_author", &["user_id"])` | index with your own name |
| `t.unique_index(&["user_id", "slug"])` | unique over several columns |
| `t.drop_index("idx_posts_status")` or `t.drop_index(&["status"])` | drop by name or by columns (`Schema::table` only) |

Index every foreign key and every column you filter or sort by often.

## Changing a table

```rust
Schema::table(db, "users", |t| {
    t.string("display_name", 100).nullable();   // add a column
    t.rename_column("name", "full_name");       // rename
    t.drop_column("legacy_flag");               // drop
    t.index(&["display_name"]);                 // add an index
})
```

- A new column on a table that already has rows must be `.nullable()` or
  have a `.default(..)`.
- On SQLite, dropping a column that is unique or a foreign key rebuilds
  the table automatically.
- Changing the type of an existing column: add a new column, copy the
  data in the same migration (`Db::statement` or the query builder), drop
  the old column, rename the new one.

## Data in migrations

```rust
use fornthulani_plugin_orm::{Executor, OrmResult, Query, Schema, pairs_from_json};
use serde_json::json;

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "posts", |t| {
        t.string("status", 20).default("draft");
    })?;
    // existing published posts get the new status
    Query::new("posts")
        .where_not_null("published_at")
        .update_on(db, pairs_from_json(&json!({ "status": "published" }))?)?;
    Ok(())
}
```

Use `Query::new("table")` (not your model) in migrations: a model may
change later, a migration must keep working as it was written.

## Seeders

```rust
// src/seeders.rs
use fornthulani_plugin_orm::{Executor, Model, OrmResult, Query, Seeder};
use serde_json::json;

pub fn all() -> Vec<Box<dyn Seeder>> {
    vec![Box::new(DemoUserSeeder), Box::new(CategorySeeder)]
}

pub struct CategorySeeder;

impl Seeder for CategorySeeder {
    fn run(&self, db: &dyn Executor) -> OrmResult<()> {
        for name in ["News", "Guides", "Releases"] {
            if !Query::new(Category::TABLE).where_eq("name", name).exists_on(db)? {
                Category::create_on(db, &json!({ "name": name }))?;
            }
        }
        Ok(())
    }
}
```

- Seeders run in the order of `all()`, each in its own transaction:
  a seeder that fails leaves no half-written data.
- Make them safe to run twice (check before inserting, as above).
- `is_production()` is `true` when `APP_ENV=production`. The generated
  demo seeder refuses to run there; do the same for any seeder with
  test passwords.

## Commands

All of them are `cargo run -- <command>` in development, or
`./target/release/<app> <command>` on a server.

| Command | What it does | In production |
|---|---|---|
| `migrate` | run the migrations that have not run yet | allowed |
| `migrate --seed` | migrate, then run all seeders | allowed (your seeders decide) |
| `migrate:status` | list every migration with `Ran` / `Pending`, batch and time | allowed |
| `migrate:rollback` | undo the last batch (one `migrate` run) | needs `--force` |
| `migrate:rollback --step=N` | undo the last N migrations | needs `--force` |
| `migrate:reset` | undo every migration | needs `--force` |
| `migrate:refresh` | reset, then migrate again | needs `--force` |
| `migrate:fresh` | drop all tables, then migrate (does not run `down`) | needs `--force` |
| `migrate:fresh --seed` | the same, then seed | needs `--force` |
| `db:seed` | run all seeders | allowed (your seeders decide) |
| `db:seed --class=CategorySeeder` | run one seeder | allowed |

Output examples:

```sh
$ cargo run -- migrate:status
Ran      00000000000001_create_jobs_tables  (batch 1, 2026-11-18T10:58:12Z)
Ran      20260101000001_create_users_table  (batch 1, 2026-11-18T10:58:12Z)
Pending  20261118110108_add_status_to_posts

$ APP_ENV=production ./target/release/blog migrate:fresh
refusing `migrate:fresh` in production: it deletes data (add --force)
```

Migration history is stored in the `migrations` table. Run `migrate`
from one place during a deploy (a release step or one container), not
from every server at once.

## Programmatic use

The commands above call the `Migrator`; you can call it from tests:

| Method | Same as |
|---|---|
| `Migrator::new(migrations).seeders(seeders)` | build it (the app does this in `migrations::migrator()`) |
| `.run(conn)` | `migrate` |
| `.run_and_seed(conn)` | `migrate --seed` |
| `.rollback(conn)` / `.rollback_steps(conn, n)` | `migrate:rollback` |
| `.reset(conn)`, `.refresh(conn)`, `.fresh(conn)` | the commands of the same name (refused in production) |
| `.fresh_force(conn)` | `migrate:fresh --force` |
| `.seed(conn)`, `.seed_one(conn, "Name")` | `db:seed` |
| `.status(conn)`, `.status_detailed(conn)` | `migrate:status` |

Next: [Reference: models and queries](26-reference-models-queries.md)
