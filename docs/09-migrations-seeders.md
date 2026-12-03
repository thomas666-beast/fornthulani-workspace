# 9. Migrations and seeders

A migration is a small Rust file that changes the database schema: create a
table, add a column, add an index. Migrations are versioned with your code,
so every developer and every server gets exactly the same schema.

## 9.1 Commands

```sh
cargo run -- migrate                 # run new migrations
cargo run -- migrate --seed          # ... and then the seeders
cargo run -- migrate:status          # what ran, when, in which batch
cargo run -- migrate:rollback        # undo the last batch
cargo run -- migrate:rollback --step=2
cargo run -- migrate:refresh --seed  # rollback all + migrate again
cargo run -- migrate:fresh --seed    # DROP every table + migrate (development!)
cargo run -- migrate:reset           # rollback all
cargo run -- db:seed                 # run all seeders
cargo run -- db:seed --class=DemoUserSeeder
```

In production (`APP_ENV=production`), the commands that delete data
(`migrate:fresh`, `migrate:reset`, `migrate:refresh`, `migrate:rollback`)
are refused unless you add `--force`.

With a release binary: `./shop migrate`, `./shop migrate:status`, and so on.

## 9.2 Creating a table

`fornthulani g model` and `g resource` write the migration for you. For a
change by hand:

```sh
$ fornthulani g migration add_sku_to_products
```

creates `src/migrations/m20261118093000_add_sku_to_products.rs` and
registers it in `src/migrations/mod.rs`. The file starts empty; fill in
`up` and `down`:

```rust
use fornthulani_plugin_orm::{Executor, OrmResult, Schema};

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "products", |t| {
        t.string("sku", 64).nullable().unique();
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, "products", |t| {
        t.drop_column("sku");
    })
}
```

A full table:

```rust
pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::create(db, "orders", |t| {
        t.id();                                                     // auto-increment primary key
        t.foreign_id("user_id").constrained("users").cascade_on_delete();
        t.string("status", 20).default("pending");
        t.decimal("total", 10, 2).default(0);
        t.text("note").nullable();
        t.boolean("paid").default(false);
        t.json("meta").nullable();
        t.timestamp("shipped_at").nullable();
        t.timestamps();                                             // created_at, updated_at
        t.soft_deletes();                                           // deleted_at
        t.index(&["user_id", "status"]);
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::drop_if_exists(db, "orders")
}
```

### Column types

`id` `string(name, len)` `text` `integer` `big_integer` `float`
`decimal(name, precision, scale)` `boolean` `date` `timestamp` `json`
`uuid` `binary` `foreign_id`, plus `timestamps()` and `soft_deletes()`.

### Modifiers

`.nullable()` `.default(v)` `.use_current()` `.unique()`
`.constrained("table")` / `.references("col")`
`.cascade_on_delete()` `.null_on_delete()` `.restrict_on_delete()`

### Indexes

`t.index(&["a", "b"])` `t.unique_index(&["email"])` `t.index_named("name", &["col"])`,
and in `Schema::table`: `add_index`, `drop_index`, `rename_column`, `drop_column`.

Money: use `decimal(name, 10, 2)` (or integer cents), never `float`.

## 9.3 Rules that keep you safe

- **Never edit a migration that already ran on a shared database.** Write a
  new one. Changing an old file does nothing on servers where it already
  ran, so the schemas drift apart.
- Always write `down`, so `migrate:rollback` works.
- Migrations run in name order. The generator prefixes a UTC timestamp, so
  you do not need to think about it.
- Each migration runs in its own transaction on SQLite and PostgreSQL. On
  MySQL/MariaDB, DDL commits automatically, so keep each migration small
  (one table or one change per file).
- Run migrations as a separate deploy step (`./shop migrate`), not on app
  startup. Then two servers starting at the same time do not race each other.

## 9.4 Seeders

Seeders fill the database with data: demo users, countries, settings.
They live in `src/seeders.rs`:

```rust
use fornthulani_plugin_orm::{Executor, Model, OrmResult, Seeder};
use serde_json::json;

use crate::models::category::Category;

pub fn all() -> Vec<Box<dyn Seeder>> {
    vec![Box::new(DemoUserSeeder), Box::new(CategorySeeder)]
}

pub struct CategorySeeder;

impl Seeder for CategorySeeder {
    fn run(&self, db: &dyn Executor) -> OrmResult<()> {
        for name in ["Books", "Music", "Games"] {
            // first_or_create: running the seeder twice is safe
            Category::first_or_create(&json!({"name": name}), &json!({}))?;
        }
        let _ = db;
        Ok(())
    }
}
```

```sh
cargo run -- db:seed --class=CategorySeeder
```

The generated `DemoUserSeeder` creates `demo@example.com` /
`hunter2hunter2` for local testing. It **refuses to run in production**:
a known password on a live server is an open door. Do the same in any
seeder that creates logins.

Next: [Authentication](10-authentication.md).
