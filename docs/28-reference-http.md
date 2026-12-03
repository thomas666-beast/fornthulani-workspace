# 28. Reference: HTTP (requests, responses, routing, server)

The `fornthulani` core crate: everything between the network and your
controller. Guided introductions: [routing](05-routing.md) and
[controllers](06-controllers.md).

```rust
use fornthulani::{Middleware, Params, Request, Resource, Response, Router, Server, ServerConfig, Status, ThulaniError};
```

## Controllers

A controller is a plain function:

```rust
pub fn show(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let id: i64 = params.parse("id")?;
    let post = Post::find_or_fail(id)?;
    Ok(post.json_response(Status::OK))
}
```

The type is `fornthulani::Controller`
(`fn(&Request, &Params) -> Result<Response, ThulaniError>`). Any error
returned with `?` becomes the right HTTP answer (table at the end).

## `Request`

| Field / method | Meaning |
|---|---|
| `req.method` | `"GET"`, `"POST"`, ... |
| `req.path` | canonical, percent-decoded path (`/posts/1`) |
| `req.query_string` | the raw query string, without `?` |
| `req.headers` | a map with **lower-case** names |
| `req.body` | the raw body bytes |
| `req.remote_addr` | `Option<SocketAddr>` of the client (the proxy's, behind a proxy) |
| `req.id` | the request id (from a well-formed `X-Request-Id`, or generated); echoed in the response and in the log |
| `req.extensions` | typed storage that middleware fills for controllers (`insert`, `get::<T>()`) |
| `req.header("Authorization")` | `Option<&str>`, case-insensitive |
| `req.content_type()` | the raw `Content-Type` |
| `req.media_type()` | `Content-Type` lower-cased without parameters (`application/json`) |
| `req.bearer_token()` | the token from `Authorization: Bearer ...` |
| `req.query()` | decoded query parameters, `Vec<(String, String)>` in order |
| `req.query_param("page")` | one decoded parameter, `Option<String>` |
| `Request::new("GET", "/posts?page=2")` | build a request by hand (tests) |

From the plugins (imported traits):

| Method | Plugin | Meaning |
|---|---|---|
| `req.input()` | validate (`ValidateExt`) | query + body merged into one JSON object |
| `req.validate(rules)`, `req.validated::<T>()` | validate | [chapter 27](27-reference-validation.md) |
| `req.json::<T>()`, `req.is_json()` | json-body (`JsonBody`) | parse the JSON body without rules |
| `req.msgpack::<T>()` | msgpack-body (`MsgPackBody`) | parse a MessagePack body |
| `req.claims::<T>()`, `req.jwt()`, `req.provided::<T>()` | auth | [chapter 29](29-reference-auth-security.md) |

The parser is strict on purpose (this is what stops request smuggling
behind a proxy): CRLF line endings only, one `Content-Length` and never
together with `Transfer-Encoding` (chunked uploads answer `501`), exactly
one `Host`, no control characters in headers, and the path is
canonicalised once: `..`, `.`, encoded slashes and control characters are
refused with `400`.

## `Response`

| Constructor | Result |
|---|---|
| `Response::json(Status::OK, &value)` | JSON from anything `Serialize` |
| `Response::json_message(Status::ACCEPTED, "queued")` | `{"message": "queued"}` |
| `Response::empty(Status::NO_CONTENT)` | no body |
| `Response::text(Status::OK, "pong")` | plain text |
| `Response::msgpack(Status::OK, &value)` | MessagePack |
| `Response::new(status, "text/csv", bytes)` | any content type |
| `.header("Cache-Control", "max-age=60")` | add a header (chainable) |
| `.get_header("content-type")` | read a header |
| `model.json_response(Status::CREATED)`, `page.json_response()` | from the ORM |

Control characters (line breaks included) are removed from header values,
and invalid header names are dropped, so a header can never be split into
two (response splitting). `Content-Length`, `Connection` and the other
framing headers are written only by the framework.

### Files

```rust
use fornthulani::{Body, FileStream};

pub fn download(_: &Request, params: &Params) -> Result<Body, ThulaniError> {
    let name = params.require("name")?;
    let file = FileStream::open_within("storage/exports", name)
        .map_err(|_| ThulaniError::NotFound("file not found".into()))?;
    Ok(Body::Stream(file))
}

router.stream_get("/exports/:name", download).with(auth::required());
```

`open_within` refuses anything that leaves the folder (`..`, absolute
paths, symlinks pointing outside). Never pass user input to
`FileStream::open`. Files are streamed, not loaded into memory.

## `Status`

| Constant | Code | Typical use |
|---|---|---|
| `OK` | 200 | read, update |
| `CREATED` | 201 | `POST` that created something |
| `ACCEPTED` | 202 | queued for later |
| `NO_CONTENT` | 204 | `DELETE` |
| `BAD_REQUEST` | 400 | malformed input |
| `UNAUTHORIZED` | 401 | no or bad token |
| `FORBIDDEN` | 403 | not allowed |
| `NOT_FOUND` | 404 | |
| `METHOD_NOT_ALLOWED` | 405 | |
| `REQUEST_TIMEOUT` | 408 | client too slow |
| `CONFLICT` | 409 | unique / foreign key conflict |
| `PAYLOAD_TOO_LARGE` | 413 | body over the limit |
| `URI_TOO_LONG` | 414 | |
| `UNSUPPORTED_MEDIA_TYPE` | 415 | wrong `Content-Type` |
| `EXPECTATION_FAILED` | 417 | |
| `UNPROCESSABLE_ENTITY` | 422 | validation failed |
| `TOO_MANY_REQUESTS` | 429 | rate limit |
| `REQUEST_HEADER_FIELDS_TOO_LARGE` | 431 | |
| `INTERNAL_SERVER_ERROR` | 500 | |
| `NOT_IMPLEMENTED` | 501 | |
| `SERVICE_UNAVAILABLE` | 503 | too many connections |
| `HTTP_VERSION_NOT_SUPPORTED` | 505 | |

Methods: `code()`, `reason()`, `is_error()`, `is_server_error()`.

## Errors: `ThulaniError`

Return any of these from a controller or middleware. In the generated
app (`api_only`), every error body is JSON: `{"message": "..."}`.

| Variant | Status | Body |
|---|---|---|
| `BadRequest(msg)` | 400 | `bad request: msg` |
| `Unauthorized(msg)` | 401 | `unauthorized: msg` |
| `Forbidden(msg)` | 403 | `forbidden: msg` |
| `NotFound(msg)` | 404 | `not found: msg` |
| `MethodNotAllowed(msg)` | 405 | `method not allowed: msg` |
| `Conflict(msg)` | 409 | `conflict: msg` |
| `PayloadTooLarge(msg)` | 413 | `payload too large: msg` |
| `UnsupportedMediaType(msg)` | 415 | `unsupported media type: msg` |
| `Unprocessable(msg)` | 422 | `unprocessable: msg` |
| `TooManyRequests(msg)` | 429 | `too many requests: msg` |
| `Internal(msg)` | 500 | `Internal Server Error` (msg is **only logged**) |
| `Io(err)` | 500 | `Internal Server Error` (only logged) |
| `Response(Box<Response>)` | any | a full response you built (validation uses this for its 422) |

Converted automatically with `?`: `OrmError` (404 / 400 / 409 / 422 /
500, see [chapter 26](26-reference-models-queries.md#errors)),
`ValidationErrors` (422), policy denials (403 / 404), `JobError` in
dispatch (500), `std::io::Error` (500).

Real answers from a running app:

```text
404  {"message":"not found: tasks not found"}
404  {"message":"Not Found"}                                   (no route)
405  {"message":"method DELETE not allowed on /hello"}
400  {"message":"bad request: invalid `id`"}                   (/tasks/abc)
400  {"message":"bad request: invalid json"}
415  {"message":"unsupported media type: expected application/json or application/x-www-form-urlencoded"}
401  {"message":"missing bearer token"}
401  {"message":"unauthorized: invalid credentials"}
403  {"message":"forbidden: This action is unauthorized."}
429  {"message":"Too Many Requests"}                           (+ Retry-After)
```

## `Router`

```rust
let mut router = Router::new();

router.get("/posts", post::index).name("posts.index");
router.get("/posts/:id", post::show).name("posts.show");
router.post("/posts", post::store).with(auth::required()).name("posts.store");
router.put("/posts/:id", post::update).with(auth::required());
router.patch("/posts/:id", post::update).with(auth::required());
router.delete("/posts/:id", post::destroy).with(auth::required());
```

| Method | Meaning |
|---|---|
| `get`, `post`, `put`, `patch`, `delete` | register a route; returns a `Route` |
| `stream_get(path, f)` | a `GET` route that returns a `Body` (files) |
| `resource("/posts", Resource::new().index(..).show(..).store(..).update(..).destroy(..))` | the five REST routes at once (`update` registers `PUT` and `PATCH`) |
| `group("/api/v1", \|r\| { r.get(..); })` | a prefix for many routes; groups can be nested |
| `path_for("posts.show")` | the pattern of a named route (`/posts/:id`) |
| `dispatch(&mut req)` | run a request through the router (tests) |

On a `Route`:

| Method | Meaning |
|---|---|
| `.name("posts.show")` | name the route |
| `.with(middleware)` | middleware for this route only; can be chained |

Paths:

- `:name` is a parameter (`/users/:user_id/posts/:id`); it matches one
  segment.
- Matching is exact and case-sensitive. `/posts/` and `/posts` are the
  same (the trailing slash is removed when the path is canonicalised).
- A path that exists with another method answers `405`, otherwise `404`.

## `Params`

| Method | Returns |
|---|---|
| `params.get("id")` | `Option<&str>` |
| `params.require("id")` | `&str` (500 if the route has no such parameter: a bug in your routes) |
| `params.parse::<i64>("id")` | the value parsed with `FromStr`; `400 invalid `id`` if it does not parse (the value is not echoed) |

## Middleware

```rust
use fornthulani::{Middleware, Request, Response, ThulaniError};

pub struct RequireJson;

impl Middleware for RequireJson {
    /// Before the controller. Ok(None) = continue, Ok(Some(resp)) = answer now, Err = reject.
    fn before(&self, req: &mut Request) -> Result<Option<Response>, ThulaniError> {
        if !req.body.is_empty() && req.media_type().as_deref() != Some("application/json") {
            return Err(ThulaniError::UnsupportedMediaType("send JSON".into()));
        }
        Ok(None)
    }

    /// After the controller, in reverse order. Can change the response.
    fn after(&self, _req: &Request, resp: &mut Response) {
        resp.extra_headers.push(("X-Api-Version".into(), "1".into()));
    }
}

// for every route:
let server = server.with_middleware(RequireJson);
// for one route:
router.post("/import", import::run).with(RequireJson);
```

Order: global middleware run first (in the order added), then route
middleware, then the controller; `after` runs in reverse. Middleware can
pass data to controllers with `req.extensions.insert(value)`.

Middleware that come with fornthulani: `JwtAuth`, `ApiKeyAuth`,
`RateLimit`, `Csrf`, `SessionLayer`, `Provide` (auth plugin), `Cors`
(cors plugin), the request logger (log plugin), `Can` (policy plugin).

## `Server`

```rust
let server = Server::with_config(router, ServerConfig::production())
    .with_app_config(cfg.clone())          // your config, readable by plugins
    .with_middleware(RateLimit::per_minute(300));
server.run_blocking("0.0.0.0:8080")?;
```

| Method | Meaning |
|---|---|
| `Server::new(router)` | development defaults |
| `Server::with_config(router, config)` | explicit limits |
| `Server::api(router)` | `ServerConfig::production()` (JSON errors, API headers) |
| `.configure(config)` | replace the config |
| `.with_app_config(value)`, `.app_config::<T>()` | store / read your own config |
| `.with_middleware(mw)` | global middleware |
| `.run_blocking(addr)` | serve until the process stops |
| `.spawn(addr)` | serve in a thread; returns `(ServerHandle, JoinHandle)`; `handle.shutdown()` stops accepting and lets running requests finish (up to 30 s) |

The generated app always uses `api_only(true)`, in development too, so
you see the same JSON errors and headers you will have in production.

## `ServerConfig`

| Field (builder method) | Default | When exceeded |
|---|---|---|
| `max_request_line` | 8 KiB | 414 |
| `max_header_bytes` | 16 KiB | 431 |
| `max_headers` | 64 | 431 |
| `max_body_bytes` (`.max_body_bytes(n)`) | 1 MiB | 413, checked **before** reading the body |
| `header_timeout` (`.header_timeout(d)`) | 10 s | 408 (stops slowloris) |
| `body_timeout` (`.body_timeout(d)`) | 30 s | 408 |
| `write_timeout` (`.write_timeout(d)`) | 30 s | connection closed |
| `max_connections` (`.max_connections(n)`) | 1024 | fast 503 |
| `api_only` (`.api_only(bool)`) | `false` (`production()`: `true`) | JSON errors, API headers |
| `security_headers` (`.security_headers(bool)`) | `true` | |

In the generated app, `[server] max_body_bytes` in `fornthulani.toml`
sets the body limit.

## Security headers

Added to every response (a header your controller sets is never
overwritten):

| Header | Value |
|---|---|
| `X-Content-Type-Options` | `nosniff` |
| `Referrer-Policy` | `no-referrer` |
| `X-Frame-Options` | `DENY` |
| `Cross-Origin-Resource-Policy` | `same-origin` |
| `X-Request-Id` | the request id |
| `Cache-Control` (api_only) | `no-store` |
| `Content-Security-Policy` (api_only) | `default-src 'none'; frame-ancestors 'none'` |
| `RateLimit-Limit`, `RateLimit-Remaining`, `RateLimit-Reset` | with the rate limiter |

`Strict-Transport-Security` (HSTS) belongs on the HTTPS proxy in front of
the app (Caddy, nginx); see [chapter 18](18-deployment.md).

## CORS (cors plugin)

Set in `fornthulani.toml`, applied by `src/plugins/cors.rs`:

| `[cors] allowed_origins` | Behaviour |
|---|---|
| `[]` (default) | CORS off: browsers on other origins cannot call the API (server-to-server and mobile still work) |
| `["https://app.example.com"]` | `Cors::restricted(..)`: only these origins; others get `403`; credentials allowed with `.allow_credentials()` |
| `["*"]` | `Cors::permissive()`: any origin, never with credentials |

Allowed request headers: `Content-Type`, `Authorization`. Exposed:
`Content-Type`, `Content-Length`, `Content-Disposition`, `X-Request-Id`.
Preflight answers are cached for one day (`max-age 86400`).

Next: [Reference: authentication and security](29-reference-auth-security.md)
