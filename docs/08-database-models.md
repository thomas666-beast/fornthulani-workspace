# 8. Database and models

fornthulani's ORM works like Eloquent: one struct per table, with
`create`, `find`, `update`, `delete`, relations, pagination and a query
builder. Everything is a bound parameter, so SQL injection is not possible
through normal use.

Supported databases:

| Database | Versions | Feature |
|---|---|---|
| SQLite | bundled, nothing to install | `sqlite` |
| PostgreSQL | 12+ | `postgres` (`postgres-tls` for TLS) |
| MySQL / MariaDB | MySQL 8.0+, MariaDB 10.5+ | `mysql` (`mysql-tls` for TLS) |

`fornthulani new app --db <driver>` sets the feature, `src/db.rs`, and
`DATABASE_URL` for you.

## 8.1 Connecting

```sh
# .env
DATABASE_URL=postgres://shop:secret@127.0.0.1:5432/shop
DATABASE_URL=mysql://shop:secret@127.0.0.1:3306/shop
DATABASE_URL=app.db                       # SQLite: a file path
```

`src/db.rs` opens a connection pool at startup (`max_connections`, default
10) and sets a statement timeout (`statement_timeout_ms`, default 5 s), so
a slow query can not block a worker forever.

## 8.2 A model

```sh
$ fornthulani g model Product name price:float stock:integer active:bool
```

```rust
// src/models/product.rs
use fornthulani_plugin_orm::Model;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: Option<i64>,              // None until saved
    pub name: String,
    pub price: f64,
    pub stock: i64,
    pub active: bool,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl Model for Product {
    const TABLE: &'static str = "products";
    const FILLABLE: &'static [&'static str] = &["name", "price", "stock", "active"];
    const HIDDEN: &'static [&'static str] = &[];
    const BOOLS: &'static [&'static str] = &["active"];

    fn id(&self) -> Option<i64> {
        self.id
    }
}
```

It also writes a migration for the table (chapter 9).

### The constants

| Constant | Default | Meaning |
|---|---|---|
| `TABLE` | (required) | table name |
| `FILLABLE` | `[]` | columns `create()` / `update()` may set. **Everything else is ignored.** |
| `HIDDEN` | `[]` | columns never put in JSON output (`password_hash`, `api_token`) |
| `BOOLS` | `[]` | `bool` columns (SQLite and MySQL store 0/1) |
| `CASTS` | `[]` | conversions: `Json`, `DateTime`, `Date`, `Enum`, `Hashed`, `Encrypted`, ... |
| `TIMESTAMPS` | `true` | fill `created_at` / `updated_at` |
| `SOFT_DELETES` | `false` | `delete()` sets `deleted_at` instead of removing the row |
| `PER_PAGE` | `15` | page size for `paginate` |
| `PRIMARY_KEY` | `"id"` | an integer key |

`FILLABLE` is your protection against mass assignment: if a client sends
`"user_id": 1` or `"is_admin": true`, it is not written unless you listed
that column. Set protected columns explicitly in code (see `force_create`
below).

## 8.3 Create, read, update, delete

```rust
use fornthulani_plugin_orm::Model;
use serde_json::json;

// create (only FILLABLE keys are used)
let p = Product::create(&json!({"name": "Mug", "price": 9.5, "stock": 10, "active": true}))?;

// create with protected columns: you decide every value
let order = Order::force_create(&json!({"user_id": user.id, "total": 9.5}))?;

// read
let p = Product::find(1)?;               // Option<Product>
let p = Product::find_or_fail(1)?;       // 404 in a controller when missing
let all = Product::all()?;
let some = Product::find_many(&[3, 1, 2])?;

// update
let mut p = Product::find_or_fail(1)?;
p.update(&json!({"price": 11.0}))?;      // FILLABLE keys only
p.stock -= 1;
p.save()?;                               // writes the struct
p.increment("stock", 5)?;

// delete
p.delete()?;                             // soft when SOFT_DELETES = true
Product::destroy(&[4, 5])?;
```

## 8.4 Queries

```rust
let cheap = Product::query()
    .where_eq("active", true)
    .where_("price", "<", 20)
    .where_like("name", "%mug%")          // case-insensitive
    .order_by_desc("created_at")
    .limit(10)
    .get()?;                              // Vec<Product>

let count = Product::query().where_eq("active", true).count()?;
let names = Product::query().pluck("name")?;                  // Vec<serde_json::Value>
let one = Product::query().where_eq("name", "Mug").first()?;  // Option
```

More: `where_in`, `where_not_in`, `where_null`, `where_between`,
`or_where`, `where_group(|q| ..)`, `where_date`, `where_json`,
`where_full_text`, `when(cond, |q| ..)`, `join`, `group_by`, `sum`, `avg`,
`exists`, `chunk_by_id`, `lazy`. The full list is in the
[ORM README](../fornthulani-plugin-orm/README.md#query-builder).

### Sorting by client input

Never put a client value into `order_by` directly. Use `sort_by` with an
allow-list; the generated `index` controllers already do this:

```rust
// GET /products?sort=-price   ("-" means descending)
Product::query().sort_by(
    req.query_param("sort").as_deref(),
    &["id", "name", "price", "created_at"],   // allowed columns
    ("id", "desc"),                           // default
)
```

A column outside the list answers `400 invalid query parameter`.

### Raw SQL

`where_raw`, `select_raw` and `Db::select` only accept `&'static str`.
You can not pass request data as SQL text by accident; values always go as
bindings:

```rust
Product::query().where_raw("price * stock > ?", vec![1000.into()])
```

## 8.5 Pagination

```rust
let page = Product::query().where_eq("active", true).paginate(page, per_page)?;
Ok(page.json_response())
```

```json
{
  "data": [ { "id": 1, "name": "Mug", "price": 9.5 } ],
  "meta": { "page": 1, "per_page": 15, "total": 42, "last_page": 3 }
}
```

`per_page` is capped at **100**, so `?per_page=1000000` can not dump your
table. `simple_paginate` skips the `COUNT(*)`; `cursor_paginate` is stable
for infinite scroll.

## 8.6 Relations

```rust
use fornthulani_plugin_orm::{Model, Relation};

impl Model for Post {
    const TABLE: &'static str = "posts";
    // ...
    fn relations() -> Vec<Relation> {
        vec![
            Relation::belongs_to::<User>("author", "user_id"),
            Relation::has_many::<Comment>("comments", "post_id"),
            Relation::belongs_to_many::<Tag>("tags", "post_tag", "post_id", "tag_id"),
        ]
    }
}
```

```rust
// eager loading: one query per relation, no N+1
let posts = Post::with(&["author", "comments", "tags"]).paginate(1, 15)?;

// only posts that have comments
let posts = Post::has("comments").get()?;

// count without loading
let posts = Post::query().with_count(&["comments"]).get()?;  // "comments_count"

// many-to-many
post.attach("tags", &[1, 2])?;
post.sync("tags", &[2, 3])?;
```

Loaded relations appear in the JSON output under their name, and `HIDDEN`
columns of related models are removed as well.

Also available: `has_one`, `has_many_through`, `has_one_through`,
`morph_many`, `morph_one`, `morph_to`.

## 8.7 Transactions

```rust
use fornthulani_plugin_orm::Db;

let order = Db::transaction(|_tx| {
    let order = Order::force_create(&json!({"user_id": uid, "total": total}))?;
    for item in &items {
        OrderItem::force_create(&json!({"order_id": order.id, "product_id": item.id}))?;
        Product::query().where_eq("id", item.id).decrement("stock", 1)?;
    }
    Db::after_commit(move || println!("order saved"));   // only after COMMIT
    Ok(order)
})?;
```

`Ok` commits, `Err` (or a panic) rolls everything back. Model calls inside
the closure join the transaction automatically. Nested transactions use
savepoints.

Jobs dispatched inside a transaction are only visible to workers after the
commit (chapter 14).

## 8.8 Soft deletes

```rust
impl Model for Post {
    const SOFT_DELETES: bool = true;      // and t.soft_deletes() in the migration
    // ...
}

post.delete()?;                           // sets deleted_at
Post::all()?;                             // deleted rows are hidden
Post::with_trashed().get()?;              // include them
Post::only_trashed().get()?;
post.restore()?;
post.force_delete()?;                     // really gone
```

## 8.9 Tables without a model

```rust
let rows = Db::table("audit_log").where_eq("user_id", 7).get()?;  // Vec<JSON rows>
```

## 8.10 Encrypted and hashed columns

```rust
const CASTS: &'static [(&'static str, Cast)] = &[
    ("iban", Cast::Encrypted),   // feature "encryption", key in ORM_ENCRYPTION_KEY
    ("pin", Cast::Hashed),       // feature "hashing", argon2id, check with verify_hash
];
```

Next: [Migrations and seeders](09-migrations-seeders.md).
