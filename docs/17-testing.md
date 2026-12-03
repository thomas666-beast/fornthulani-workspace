# 17. Testing

Rust's own test runner is all you need: `cargo test`. No extra tool, no
special framework. This chapter shows four levels, from fastest to most
complete.

| Level | What | Speed |
|---|---|---|
| 1. unit tests | services, plain functions | instant |
| 2. policy tests | who may do what | instant |
| 3. HTTP tests | a real server in the test | fast |
| 4. `curl.sh` | the running app, end to end | a few seconds |

## 17.1 Unit tests for services

Keep business rules in `src/services/` as plain functions. They are easy
to test because they do not need HTTP or a database.

```rust
// src/services/pricing.rs
pub fn total_with_vat(net: f64, vat_percent: f64) -> f64 {
    ((net * (100.0 + vat_percent)).round()) / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_vat() {
        assert_eq!(total_with_vat(100.0, 20.0), 120.0);
    }
}
```

```bash
cargo test                  # all tests
cargo test pricing          # only tests whose name contains "pricing"
```

## 17.2 Policy tests

Policies are plain structs, so you can test them without a server or a
database. Write down your security rules as tests: if someone changes a
rule by mistake, the test fails.

```rust
// at the end of src/policies/order_policy.rs
#[cfg(test)]
mod tests {
    use super::*;
    use fornthulani_plugin_policy::Decision;

    fn user(id: i64) -> User {
        User { id: Some(id), email: format!("u{id}@example.com"), password_hash: String::new(),
               created_at: None, updated_at: None }
    }
    fn order(owner: i64) -> Order {
        Order { id: Some(1), user_id: owner, total: 10.0, note: None, paid: false,
                category_id: 1, created_at: None, updated_at: None }
    }

    #[test]
    fn only_the_owner_can_update() {
        assert_eq!(OrderPolicy.update(&user(1), &order(1)), Decision::Allow);
        assert_ne!(OrderPolicy.update(&user(2), &order(1)), Decision::Allow);
    }
}
```

(The fields of `User` and `Order` are the ones in your `src/models/`.)

## 17.3 Use a separate test database

Tests that touch the database should never use your development data.
Environment variables win over `.env` (chapter 4), so:

```bash
DATABASE_URL=storage/test.sqlite cargo run -- migrate:fresh --seed
DATABASE_URL=storage/test.sqlite cargo test -- --test-threads=1
```

For MySQL/MariaDB or PostgreSQL, create a database such as `shop_test`
and point `DATABASE_URL` at it the same way. `--test-threads=1` makes
tests that share one database run one after another.

## 17.4 HTTP tests with a real server

`Server::spawn` starts the server in a background thread, so a test can
send real HTTP requests. Put this in `src/http_tests.rs` and add
`#[cfg(test)] mod http_tests;` to `src/main.rs`:

```rust
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

/// Start the app on a free port, the same way main.rs does.
fn start() -> String {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let addr = format!("127.0.0.1:{port}");
    let cfg = crate::config::get();
    crate::db::connect(cfg).unwrap();
    let jwt = crate::plugins::auth::jwt();
    let server = fornthulani::Server::with_config(
        crate::app::build_router(jwt.clone()),
        fornthulani::ServerConfig::development().api_only(true),
    )
    .with_app_config(cfg.clone());
    let server = crate::plugins::register(server, jwt);
    let (_handle, _join) = server.spawn(&addr).unwrap();
    addr
}

/// A tiny HTTP GET: returns (status, body).
fn get(addr: &str, path: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let code = out[9..12].parse().unwrap();
    let body = out.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (code, body)
}

#[test]
fn hello_works_and_me_needs_a_token() {
    let addr = start();
    assert_eq!(get(&addr, "/hello").0, 200);

    let (code, body) = get(&addr, "/me");
    assert_eq!(code, 401);
    assert!(body.contains("message"));
}
```

If you prefer a nicer HTTP client, add one as a dev-dependency (for
example `ureq`) and use it instead of the `get` helper.

## 17.5 Testing jobs

Jobs are structs with a `run` method, so the logic can be tested
directly. To test the full path (dispatch, queue, worker), dispatch the
job and then run the worker once:

```bash
cargo run -- queue:work --once      # run one job and exit
cargo run -- queue:status           # how many are pending, running, failed
cargo run -- queue:failed           # failed jobs and their errors
```

## 17.6 End to end with `curl.sh`

Every generated project has `curl.sh`. Start the app, then run it. It
logs in, calls the routes and checks the status codes, including the
security ones (401 without a token or with bad credentials, 415 for a
wrong content type).

```bash
cargo run -- migrate --seed
cargo run &                      # or in a second terminal
./curl.sh
BASE=http://127.0.0.1:9000 ./curl.sh     # another address
```

Add a few lines for every new route, for example a 422 check:

```bash
S=$(status -X POST "$BASE/orders" -H "authorization: Bearer $TOKEN" \
  -H 'content-type: application/json' -d '{}')
[[ "$S" == "422" ]] && ok "POST /orders (empty) -> 422" || no "POST /orders empty ($S)"
```

Add a check like this for every new route. It is the quickest way to know that
the API still works after a change.

## 17.7 In CI

A simple GitHub Actions job:

```yaml
- run: cargo fmt --all -- --check
- run: cargo clippy --all-targets -- -D warnings
- run: DATABASE_URL=storage/test.sqlite cargo run -- migrate:fresh --seed
- run: DATABASE_URL=storage/test.sqlite cargo test -- --test-threads=1
- run: cargo audit                # known security issues in dependencies
```

Next: [Deployment](18-deployment.md).
