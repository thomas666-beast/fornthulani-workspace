# 5. Routing

A route connects an HTTP method and a path to a controller function.
Routes live in `src/routes/<feature>.rs`, one file per feature, and every
file is registered in `src/routes/mod.rs`.

## 5.1 Your first route

```sh
$ fornthulani g route orders
```

creates `src/routes/orders.rs` and `src/controllers/orders.rs` and wires
them in:

```rust
// src/routes/orders.rs
use fornthulani::Router;

use crate::controllers::orders;

pub fn register(router: &mut Router) {
    router.get("/orders", orders::index).name("orders.index");
}
```

```rust
// src/routes/mod.rs
pub mod auth;
pub mod hello;
pub mod orders;          // added by the generator

pub fn register(router: &mut Router, jwt: Jwt) {
    hello::register(router);
    orders::register(router); // added by the generator
    auth::register(router, jwt);
}
```

## 5.2 Methods

```rust
router.get("/orders", orders::index);
router.post("/orders", orders::store);
router.put("/orders/:id", orders::update);
router.patch("/orders/:id", orders::update);
router.delete("/orders/:id", orders::destroy);
```

- A path that exists with another method answers `405 Method Not Allowed`
  with an `Allow` header.
- An unknown path answers `404 {"message":"Not Found"}`.

## 5.3 Route parameters

A segment that starts with `:` is a parameter:

```rust
router.get("/users/:user_id/orders/:id", orders::show);
```

```rust
pub fn show(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let user_id: i64 = params.parse("user_id")?; // "abc" -> 400 invalid `user_id`
    let id: i64 = params.parse("id")?;
    let slug = params.get("slug");              // Option<&str>, no parsing
    // ...
}
```

`params.parse::<T>()` works for any type that implements `FromStr`
(`i64`, `u32`, `uuid::Uuid`, ...). A bad value answers `400` and the bad
value is never echoed back to the client.

Paths are matched exactly and case-sensitively, after the server has
cleaned them: `//orders`, `/orders/../admin` or encoded slashes (`%2F`)
cannot sneak around a route.

## 5.4 Query strings

```rust
// GET /orders?page=2&status=paid
let page: u64 = req.query_param("page").and_then(|p| p.parse().ok()).unwrap_or(1);
let status = req.query_param("status");          // Option<String>, decoded
let all: Vec<(String, String)> = req.query();    // every pair, in order
```

## 5.5 Route middleware: `.with()`

Attach middleware to one route. It runs before the controller and can stop
the request:

```rust
use crate::plugins::auth;
use fornthulani_plugin_auth::prelude::RateLimit;

router
    .post("/orders", orders::store)
    .with(auth::required())               // 401 without a valid token
    .with(RateLimit::per_minute(30))      // 429 after 30 per minute per IP
    .name("orders.store");
```

Middleware attached with `.with()` runs in the order you write it, after
the global middleware from `src/plugins/mod.rs`.

## 5.6 Named routes

`.name("orders.store")` gives a route a name. You can look up the pattern
later with `router.path_for("orders.store")`, which is handy in tests and
for building links.

## 5.7 Groups and API versions

```rust
// src/routes/mod.rs
pub fn register(router: &mut Router, jwt: Jwt) {
    router.group("/api/v1", |r| {
        hello::register(r);
        orders::register(r);   // now GET /api/v1/orders
        auth::register(r, jwt);
    });
}
```

Groups can be nested (`/api` then `/v1`). When you need a breaking change,
add a `/api/v2` group next to `/api/v1` and keep both running until all
clients have moved.

The generator makes groups for you when you give a folder:

```sh
fornthulani g resource admin/Order total:decimal   # /admin/orders
fornthulani g route admin/stats                    # GET /admin/stats
```

Both go into one file, `src/routes/admin/mod.rs`:

```rust
pub fn register(router: &mut Router) {
    router.group("/admin", |router| {
        order::register(router);   // /admin/orders, names admin.orders.*
        stats::register(router);   // /admin/stats, name admin.stats
        // fornthulani:group-register
    });
}
```

`src/routes/mod.rs` calls `admin::register(router)` once. Keep the
`// fornthulani:group-register` line: new routes of the folder are added
above it. All the rules are in
[chapter 32](32-reference-config-cli.md#generating-into-folders).

## 5.8 Resource routes

`fornthulani g resource Order ...` writes the five REST routes for you
(see chapter 8). You can also use the builder by hand:

```rust
use fornthulani::Resource;

router.resource(
    "/orders",
    Resource::new()
        .index(orders::index)     // GET    /orders
        .store(orders::store)     // POST   /orders
        .show(orders::show)       // GET    /orders/:id
        .update(orders::update)   // PUT and PATCH /orders/:id
        .destroy(orders::destroy) // DELETE /orders/:id
);
```

Leave out the ones you do not need. The generated resource files list the
routes one by one instead, because then each line can get its own
`.with(...)` (public reads, protected writes).

## 5.9 Listing routes

There is no route-list command yet. Every route is in `src/routes/`, one
file per feature, so `grep -rn '\.get(\|\.post(\|\.put(\|\.patch(\|\.delete(' src/routes`
gives you the full list.

Next: [Controllers, requests and responses](06-controllers.md).
