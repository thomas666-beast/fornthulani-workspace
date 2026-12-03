# 6. Controllers, requests and responses

A controller is a plain function:

```rust
pub fn show(req: &Request, params: &Params) -> Result<Response, ThulaniError>
```

No traits, no macros, no async. It gets the request and the route
parameters and returns either a response or an error. Every `?` inside it
turns a failure into the right HTTP answer.

Keep controllers **thin**: read input, check permissions, call a model or
a service, return JSON. Business rules go into `src/services/` (chapter 19).

## 6.1 A complete controller

```rust
use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_orm::Model;
use fornthulani_plugin_policy::Ability;
use fornthulani_plugin_validate::ValidateExt;

use crate::models::order::Order;
use crate::policies;
use crate::requests::order::UpdateOrder;

/// PATCH /orders/:id
pub fn update(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let mut order = Order::find_or_fail(params.parse("id")?)?; // 400 / 404
    policies::authorize(req, Ability::Update, &order)?;        // 401 / 403
    let input: UpdateOrder = req.validated()?;                 // 415 / 400 / 422
    order.update(&input)?;                                     // observers run here
    Ok(order.json_response(Status::OK))                        // 200 + JSON
}
```

## 6.2 Reading the request

| What | Code | Result |
|---|---|---|
| a header | `req.header("x-tenant")` | `Option<&str>`, case-insensitive |
| the bearer token | `req.bearer_token()` | `Option<&str>` |
| content type | `req.media_type()` | `Some("application/json")` |
| one query value | `req.query_param("page")` | `Option<String>` |
| all query values | `req.query()` | `Vec<(String, String)>` |
| JSON body | `req.json::<T>()?` | needs `use fornthulani_plugin_json_body::JsonBody;` |
| validated input | `req.validated::<T>()?` | chapter 7 |
| method, path | `req.method`, `req.path` | `String` |
| client address | `req.remote_addr` | `Option<SocketAddr>` |
| request id | `req.id` | also sent back as `X-Request-Id` |
| signed-in user | `crate::plugins::auth::user(req)?` | chapter 10 |

`req.json()` answers `415` if the `Content-Type` is not JSON and `400` if
the body is empty or broken. Add `#[serde(deny_unknown_fields)]` to the
struct to refuse unknown keys too. For anything a user sends, prefer
`req.validated()`: it also checks the values.

## 6.3 Building the response

```rust
Response::json(Status::OK, &value)                 // any Serialize type
Response::json(Status::CREATED, &json!({"id": 7}))
Response::empty(Status::NO_CONTENT)                // 204, no body
Response::json_message(Status::ACCEPTED, "queued") // {"message":"queued"}
Response::text(Status::OK, "pong")                 // text/plain
Response::msgpack(Status::OK, &value)              // application/msgpack

Response::json(Status::OK, &value)
    .header("Cache-Control", "no-store")           // extra headers
```

Models have shortcuts: `order.json_response(Status::OK)` and
`page.json_response()` for paginated lists. They use the model's `HIDDEN`
list, so a password hash can never end up in a response.

Status constants: `OK` `CREATED` `ACCEPTED` `NO_CONTENT` `BAD_REQUEST`
`UNAUTHORIZED` `FORBIDDEN` `NOT_FOUND` `METHOD_NOT_ALLOWED` `CONFLICT`
`PAYLOAD_TOO_LARGE` `UNSUPPORTED_MEDIA_TYPE` `UNPROCESSABLE_ENTITY`
`TOO_MANY_REQUESTS` `INTERNAL_SERVER_ERROR` `SERVICE_UNAVAILABLE` and more.

## 6.4 Errors

Return a `ThulaniError` and the framework sends the right status with a
JSON body:

| Error | Status | Client sees |
|---|---|---|
| `BadRequest("...")` | 400 | `{"message":"bad request: ..."}` |
| `Unauthorized("...")` | 401 | `{"message":"unauthorized: ..."}` |
| `Forbidden("...")` | 403 | `{"message":"forbidden: ..."}` |
| `NotFound("...")` | 404 | `{"message":"not found: ..."}` |
| `Conflict("...")` | 409 | `{"message":"conflict: ..."}` |
| `Unprocessable("...")` | 422 | `{"message":"unprocessable: ..."}` |
| `TooManyRequests("...")` | 429 | `{"message":"too many requests: ..."}` |
| `Internal("...")`, `Io(..)` | 500 | `{"message":"Internal Server Error"}` only |
| `Response(Box<Response>)` | any | that exact response |

```rust
if order.status == "shipped" {
    return Err(ThulaniError::Conflict("order already shipped".into()));
}
```

Security note: the text of a 4xx error is shown to the client, so never put
secrets or internal details in it. The text of a 500 is **never** shown: it
goes to the log only. So database errors, file paths and SQL can not leak.

Database errors convert automatically:

| ORM error | Status |
|---|---|
| row not found (`find_or_fail`) | 404 |
| unique or foreign key constraint (e.g. same email twice) | 409 `the request conflicts with existing data` |
| invalid query (e.g. unknown sort column) | 400 `invalid query parameter` |
| `OrmError::Rejected("...")` from your observer or model hook | 422 with your message |
| anything else | 500 (details in the log) |

## 6.5 Services

When the same logic is used in two controllers, a job and a CLI command,
move it out of the controller:

```sh
$ fornthulani g service billing
```

```rust
// src/services/billing.rs
pub fn total_with_tax(net_cents: i64, rate_percent: i64) -> i64 {
    net_cents + net_cents * rate_percent / 100
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds_tax() {
        assert_eq!(super::total_with_tax(1000, 20), 1200);
    }
}
```

Services do not know about HTTP, so they are easy to test (chapter 17).

## 6.6 Other body formats

- `fornthulani-plugin-msgpack-body`: `req.msgpack::<T>()?` and
  `Response::msgpack(..)` for compact binary APIs between services.
- Form posts (`application/x-www-form-urlencoded`) work with
  `req.validated()` and `req.input()` out of the box.
- File downloads: a `stream_get` route can return
  `fornthulani::FileStream::open_within(root, name)`, which refuses paths
  that leave `root`, so `../../etc/passwd` cannot be served.

Next: [Validation](07-validation.md).
