# 26. Reference: models and queries

Every model constant, model method, query method and database function,
grouped by what you want to do. The guided introduction is
[chapter 8](08-database-models.md); field types are in
[chapter 24](24-model-types.md).

Imports used on this page:

```rust
use fornthulani_plugin_orm::{Cast, Db, Model, Query, Relation};
use serde_json::json;
```

Every method that touches the database returns `OrmResult<T>`. In a
controller, `?` turns an error into the right HTTP answer (see
[Errors](#errors) at the end).

## Model constants

| Constant | Default | Meaning |
|---|---|---|
| `TABLE` | required | table name |
| `PRIMARY_KEY` | `"id"` | primary key column |
| `TIMESTAMPS` | `true` | fill `created_at` / `updated_at` automatically |
| `SOFT_DELETES` | `false` | `delete()` sets `deleted_at` instead of deleting; queries skip deleted rows |
| `FILLABLE` | `&[]` | columns `create()` / `update()` may write; anything else is ignored (deny by default) |
| `HIDDEN` | `&[]` | columns never included in `public_json()` / `json_response()` |
| `BOOLS` | `&[]` | boolean columns (SQLite stores 0/1) |
| `CASTS` | `&[]` | conversions per column ([chapter 24](24-model-types.md#4-casts)) |
| `PER_PAGE` | `15` | default page size |
| `CONNECTION` | `None` | named connection to use instead of the default |
| `MORPH_NAME` | table name | the type stored in polymorphic relations |

Methods you implement:

| Method | Required | Meaning |
|---|---|---|
| `fn id(&self) -> Option<i64>` | yes | return the primary key |
| `fn relations() -> Vec<Relation>` | no | the model's relations |
| `fn global_scope(q: Query) -> Query` | no | a condition added to every query (e.g. `q.where_eq("tenant_id", ..)`) |
| `fn boot()` | no | runs once before the first query; register observers here |
| `creating`, `created`, `updating`, `updated`, `saving`, `saved`, `deleting`, `deleted`, `restoring`, `restored` | no | event hooks inside the model; observers ([chapter 31](31-reference-policies-observers.md)) are usually cleaner |

## Reading

| Call | Returns | Notes |
|---|---|---|
| `Post::all()` | `Vec<Post>` | avoid on big tables; paginate instead |
| `Post::find(1)` | `Option<Post>` | |
| `Post::find_or_fail(1)` | `Post` | `404` if missing |
| `Post::find_many(&[3, 1, 2])` | `Vec<Post>` | in the order of the ids |
| `Post::first_where(&json!({"slug": "hello"}))` | `Option<Post>` | |
| `Post::query()...get()` | `Vec<Post>` | the query builder, below |
| `Post::with(&["author"])` | builder | start a query that eager-loads relations |
| `Post::with_trashed()` / `Post::only_trashed()` | builder | soft deletes: include / only deleted rows |
| `Post::has("comments")` / `Post::doesnt_have("comments")` | builder | posts with / without comments |
| `Post::where_has("comments", \|q\| q.where_eq("approved", true))` | builder | posts with at least one approved comment |
| `Post::paginate(page, per_page)` | `Page<Post>` | see [Pagination](#pagination) |
| `post.fresh()` | `Option<Post>` | read the row again |

## Creating

| Call | Notes |
|---|---|
| `Post::create(&input)` | only `FILLABLE` keys are written; returns the saved model with its id |
| `Post::force_create(&json!({..}))` | writes every key; only with values you control (e.g. `user_id` from the token) |
| `Post::first_or_create(&search, &extra)` | find by `search`, or create with `search` + `extra` |
| `Post::first_or_new(&search, &extra)` | the same, without saving |
| `Post::update_or_create(&search, &values)` | update the match, or create it |
| `Post::insert_many(&[json!({..}), ..])` | one `INSERT` for many rows; no events, no casts |
| `Post::insert_get_ids(&rows)` | the same, returns the new ids |
| `Post::upsert(&rows, &["slug"], &["title"])` | insert, or update `title` when `slug` exists |
| `post.replicate()` | a copy without id and timestamps, not saved yet |

`input` can be any `Serialize` value: your `Store<Model>` struct, a
`json!({..})`, a `HashMap`.

## Updating

| Call | Notes |
|---|---|
| `post.update(&input)` | only `FILLABLE` keys; fires `updating` / `updated`; updates the struct |
| `post.title = "New".into(); post.save()` | saves every field (inserts if `id` is `None`) |
| `post.increment("views", 1)` / `post.decrement("stock", 2)` | atomic `SET views = views + 1` |
| `post.touch()` | set `updated_at` to now |
| `Post::query().where_eq("draft", true).update(&json!({"draft": false}))` | many rows at once; returns the count |

## Deleting

| Call | Notes |
|---|---|
| `post.delete()` | soft delete if `SOFT_DELETES`, else a real `DELETE` |
| `post.force_delete()` | real `DELETE`, even with soft deletes |
| `post.restore()` | undo a soft delete |
| `Post::destroy(&[1, 2, 3])` | delete by ids |
| `Post::query().where_(..).delete()` | many rows |
| `Post::prune_deleted(Duration::from_secs(30 * 86400))` | permanently remove rows soft-deleted more than 30 days ago |
| `Post::truncate()` | empty the table |

An `update()` or `delete()` on a query **without any condition** is
refused, so a missing `where` cannot wipe a table. To really touch every
row, say so: `Post::query().all_rows().delete()`.

## The query builder

`Post::query()` returns a `Builder<Post>`. Chain conditions, then finish
with a terminal method (`get`, `first`, `count`, `paginate`, ...).

```rust
let posts = Post::query()
    .where_eq("published", true)
    .where_("views", ">=", 100)
    .where_like("title", "%rust%")
    .order_by("created_at", "desc")
    .limit(10)
    .get()?;
```

Every value is sent as a bound parameter. Column names are checked
(letters, digits, `_`, `.`), so they can never inject SQL either.

### Conditions

| Method | SQL |
|---|---|
| `where_eq(col, v)` | `col = ?` |
| `where_(col, op, v)` | `op` is one of `=` `!=` `<>` `<` `<=` `>` `>=` `like` `not like` `ilike` `not ilike` |
| `or_where(col, op, v)`, `or_where_eq(col, v)` | `OR ...` |
| `where_all(&json!({"a": 1, "b": 2}))` | `a = 1 AND b = 2` |
| `where_like(col, "%x%")`, `or_where_like` | case-insensitive `LIKE` on every database |
| `where_in(col, [1, 2])`, `or_where_in`, `where_not_in` | `IN (...)` (at most 10 000 values by default, `max_in_list(n)` to change) |
| `where_any_of(col, vals)` | same as `where_in` |
| `where_null(col)`, `where_not_null(col)`, `or_where_null`, `or_where_not_null` | `IS NULL` |
| `where_between(col, lo, hi)`, `where_not_between` | `BETWEEN` |
| `where_column("updated_at", ">", "created_at")`, `or_where_column` | compare two columns |
| `where_any(&["title", "body"], "like", "%x%")` | any of the columns matches |
| `where_all_of(&["a", "b"], ">", 0)` | all of the columns match |
| `where_group(\|q\| q.where_eq(..).or_where_eq(..))`, `or_where_group`, `where_nested` | parentheses |
| `where_date(col, op, "2026-01-01")` | compare the date part |
| `where_year(col, op, 2026)`, `where_month`, `where_day` | compare a part of a date |
| `where_time(col, op, "12:00:00")` | compare the time part |
| `where_json("meta->color", op, v)` | a key inside a JSON column |
| `where_full_text(&["title", "body"], "rust orm")`, `where_full_text_lang(.., "english")` | full-text search (PostgreSQL / MySQL) |
| `where_fts5("id", "posts_fts", "rust")` | SQLite FTS5 search |
| `where_exists(sub)`, `where_not_exists(sub)` | `EXISTS (subquery)` |
| `where_in_sub(col, sub)`, `where_not_in_sub` | `col IN (subquery)` |
| `where_raw("price * stock > ?", vec![1000.into()])`, `or_where_raw` | raw SQL (literal strings only, values through `?`) |
| `when(cond, \|q\| ..)` | apply only if `cond` is true |
| `scope(f)` | apply a reusable function `fn published(b: Builder<Post>) -> Builder<Post>` |

### Relations in queries

| Method | Meaning |
|---|---|
| `with(&["author", "comments.author"])` | eager-load (one query per relation level, no N+1) |
| `with_where("comments", \|q\| q.where_eq("approved", true))` | eager-load with a condition |
| `with_count(&["comments"])` | adds `comments_count` |
| `with_count_where("comments", \|q\| ..)` | count with a condition |
| `with_sum("items", "price")`, `with_avg`, `with_min`, `with_max` | adds `items_sum_price`, ... |
| `with_exists(&["comments"])` | adds `comments_exists` (`true` / `false`) |
| `has(rel)`, `doesnt_have(rel)`, `where_has(rel, f)`, `or_where_has`, `where_doesnt_have` | filter by related rows |
| `without_global_scope()` | skip the model's `global_scope` |

### Order, limit, select

| Method | Meaning |
|---|---|
| `order_by(col, "asc" \| "desc")`, `order_by_desc(col)` | sort |
| `latest()` / `oldest()` | by `created_at` |
| `latest_by(col)` / `oldest_by(col)` | by another column |
| `order_by_json("meta->rank", "asc")` | by a key in a JSON column |
| `order_by_raw("...")` | raw (literal only) |
| `in_random_order()`, `random(n)` | random order, `n` random rows |
| `reorder()` | remove previous ordering |
| `sort_by(req.query_param("sort").as_deref(), &["id", "title"], ("id", "desc"))` | sort from client input: `?sort=title` or `?sort=-title`; a column not in the list answers `400` |
| `limit(n)` / `take(n)`, `offset(n)` / `skip(n)` | limit |
| `select(["id", "title"])`, `select_raw(..)` | choose columns |
| `distinct()` | `SELECT DISTINCT` |
| `join(table, a, op, b)`, `left_join` | joins (at most 16 by default, `max_joins(n)`) |
| `group_by(["status"])`, `having_raw(..)` | grouping (on raw `Query`) |
| `lock_for_update()`, `shared_lock()` | row locks, inside a transaction |
| `dump()` | print the SQL and bindings (development) |
| `to_sql()` | the SQL and bindings as values |

### Terminal methods

| Method | Returns |
|---|---|
| `get()` | `Vec<M>` |
| `first()` | `Option<M>` |
| `first_or_fail()` | `M` or `404` |
| `sole()` | exactly one: `404` if none, `400` if more than one |
| `count()`, `exists()`, `doesnt_exist()` | `u64`, `bool` |
| `sum(col)` | `f64` |
| `avg(col)` | `Option<f64>` |
| `min(col)`, `max(col)` | JSON value |
| `pluck(col)` | `Vec<Value>` |
| `pluck_keyed::<K, V>(key, val)` | `HashMap<K, V>` |
| `value(col)` | `Option<Value>` from the first row |
| `count_if(\|q\| ..)`, `sum_if(col, \|q\| ..)` | aggregate with an extra condition |
| `paginate(page, per)`, `simple_paginate`, `cursor_paginate(per, cursor)`, `cursor_paginate_desc` | pages |
| `chunk_by_id(500, \|batch\| { ..; Ok(true) })` | process in batches (return `Ok(false)` to stop) |
| `chunk_by_offset(500, f)` | the same by offset (keeps your ordering) |
| `lazy(500)` | an iterator that loads 500 rows at a time |
| `cursor(500, \|item\| { ..; Ok(true) })` | one model at a time |
| `update(&attrs)`, `increment(col, n)`, `decrement(col, n)` | write to every matching row |
| `delete()`, `force_delete()`, `prune_deleted(age)` | delete matching rows |

Every terminal method also has an `_on(ex, ..)` version (`get_on`,
`first_on`, ...) that runs on a given connection or transaction.

## Pagination

| Method | JSON (`.json_response()`) | Use when |
|---|---|---|
| `paginate(page, per_page)` | `{"data": [...], "meta": {"total", "page", "per_page", "last_page"}}` | you need page numbers |
| `simple_paginate(page, per_page)` | `{"data": [...], "meta": {"page", "per_page", "has_more"}}` | big tables (no `COUNT`) |
| `cursor_paginate(per_page, cursor)` | `{"data": [...], "meta": {"per_page", "next_cursor"}}` | infinite scroll, very big tables |

`page` starts at 1. `per_page` is limited to 1..100 (`MAX_PER_PAGE`), so a
client cannot ask for a million rows. The cursor is opaque and is checked
when decoded; a malformed cursor answers `400`.

## Relations

Defined in `relations()`:

```rust
fn relations() -> Vec<Relation> {
    vec![
        Relation::belongs_to::<User>("author", "user_id"),
        Relation::has_many::<Comment>("comments", "post_id"),
        Relation::has_one::<Cover>("cover", "post_id"),
        Relation::belongs_to_many::<Tag>("tags", "post_tag", "post_id", "tag_id")
            .with_pivot(&["position"])
            .with_timestamps(),
        Relation::morph_many::<Self, Like>("likes", "likeable"),
    ]
}
```

| Constructor | Meaning |
|---|---|
| `has_many::<R>(name, foreign_key)` | many `R` rows have `foreign_key = self.id` |
| `has_one::<R>(name, foreign_key)` | one `R` row |
| `belongs_to::<R>(name, foreign_key)` | `self.foreign_key = R.id` |
| `belongs_to_many::<R>(name, pivot, foreign_pivot_key, related_pivot_key)` | many-to-many through a pivot table |
| `has_many_through::<R>(name, through, first_key, second_key)` | `Country -> users -> posts` |
| `has_one_through::<R>(..)` | the same, one row |
| `morph_many::<P, R>(name, morph)` / `morph_one` | polymorphic children (`<morph>_type`, `<morph>_id`) |
| `morph_to(name, morph).morph_type::<A>().morph_type::<B>()` | the polymorphic parent |
| `.local_key(col)`, `.owner_key(col)` | use another key than `id` |
| `.with_pivot(&[..])`, `.with_timestamps()` | pivot columns to load / fill |

Using them:

| Call | Meaning |
|---|---|
| `post.load(&["comments"])`, `post.load_missing(&[..])` | load into the struct field |
| `Post::load_many(&mut posts, &["author"])` | load for a list (one query) |
| `post.relation_loaded("comments")` | `bool` |
| `post.related::<Comment>("comments")` | a builder for the related rows; add conditions |
| `post.attach("tags", &[1, 2])`, `attach_with("tags", &[3], &json!({"position": 1}))` | add pivot rows |
| `post.detach("tags", &[1])` | remove pivot rows |
| `post.sync("tags", &[2, 3])` | make the pivot exactly these ids; returns what was attached / detached |

How to declare relation fields in the struct is in
[chapter 24](24-model-types.md#10-relation-fields).

## Output

| Call | Result |
|---|---|
| `post.public_json()` | JSON without `HIDDEN` columns, with loaded relations |
| `post.to_json()` | JSON with everything (do not send it to clients) |
| `post.json_response(Status::OK)` | a `Response` from `public_json()` |
| `page.json_response()` | a `200` response for a page |

## Transactions

```rust
let order = Db::transaction(|tx| {
    let order = Order::create_on(tx, &input)?;
    Product::query().where_eq("id", input.product_id).increment_on(tx, "stock", -1)?;
    SendReceipt { order_id: order.id.unwrap_or(0) }.dispatch_on(tx)?;
    Ok(order)
})?;
```

- If the closure returns `Err`, everything is rolled back,
  including the job.
- A transaction inside a transaction becomes a savepoint.
- `Db::after_commit(|| ..)` runs code only once the outermost transaction
  has committed (and never if it rolls back).
- `fornthulani_plugin_orm::in_transaction()` tells you whether you are in
  one.
- Use the `_on(tx, ..)` methods inside the closure.

## The `Db` handle

| Function | Meaning |
|---|---|
| `Db::set(conn)` | set the default connection (the app does this in `src/db.rs`) |
| `Db::add_connection("reports", conn)`, `Db::has_connection`, `Db::connection(Some("reports"))` | more databases; use with `const CONNECTION` or `.on("reports")` |
| `Db::table("posts")` | a raw `Query` (rows are JSON maps, no model) |
| `Db::select("SELECT ... WHERE id = ?", &[1.into()])` | raw read, literal SQL only |
| `Db::statement("UPDATE ...", &[..])` | raw write, literal SQL only |
| `Db::transaction(f)`, `Db::transaction_on(conn, f)` | transactions |
| `Db::after_commit(f)` | see above |
| `Db::listen(\|event\| ..)`, `Db::forget_listener(id)`, `Db::stop_listening()` | observe every query (SQL, bindings count, time) |
| `Db::on_slow_query(threshold, f)`, `Db::log_slow_queries(threshold)` | report slow queries |
| `Db::stats()`, `Db::reset_stats()` | counters: queries, failures, time, transactions, pool |
| `Db::set_statement_timeout(Some(Duration))` | abort queries that run too long (the app sets 5 s) |
| `Db::set_encryption_key(key)` | for `Cast::Encrypted` |

Raw SQL methods accept only `&'static str`, a string literal in your
code. Request data cannot become SQL even by mistake: pass values as
parameters (`?`).

## Raw `Query`

`Query::new("table")` (or `Db::table`) works on rows as JSON maps, without
a model. Useful in migrations, reports and admin scripts.

| Method | Meaning |
|---|---|
| all conditions and ordering above | the same names |
| `get()`, `first()` | `Vec<Row>` / `Option<Row>` (`Row` is a JSON map) |
| `insert(pairs)`, `insert_get_id(pairs, "id")` | insert one row (`pairs_from_json(&json!({..}))?` builds `pairs`) |
| `insert_many(&rows)`, `insert_or_ignore(&rows)`, `upsert(&rows, unique_by, update)` | bulk |
| `update(pairs)`, `delete()` | write |
| `truncate_cascade()` | PostgreSQL `TRUNCATE ... CASCADE` |
| `group_by(cols)`, `having_raw(sql, params)`, `alias(name)` | reports |

## Errors

Every database error becomes a clear HTTP answer when you use `?` in a
controller. The client never sees SQL or internal details; the full error
is in the log with the request id.

| `OrmError` | When | HTTP |
|---|---|---|
| `NotFound` | `find_or_fail`, `first_or_fail`, `sole` | `404` `{"message":"not found: posts not found"}` |
| `Invalid` | bad column name, sort not allowed, bad cursor, a value a cast refuses | `400` `{"message":"bad request: invalid query parameter"}` |
| `Constraint` | unique, foreign key or check violated | `409` `{"message":"conflict: the request conflicts with existing data"}` |
| `Rejected(msg)` | you return it from a hook or observer | `422` `{"message":"unprocessable: <your message>"}` |
| `Db` | connection lost, timeout, other database errors | `500` `{"message":"Internal Server Error"}` |
| `NoConnection` | no database configured | `500` |

Return `Err(OrmError::Rejected("paid orders cannot be deleted".into()))`
from a `deleting` hook to refuse an action with a message the client can
show.

Next: [Reference: validation](27-reference-validation.md)
