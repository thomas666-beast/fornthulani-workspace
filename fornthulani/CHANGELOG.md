# Changelog

## 0.2.0

Security hardening and a production API mode. **Breaking changes** are
marked with ⚠.

### Security
- Request limits (line, header section, header count, body) and total
  head/body deadlines; `Content-Length` is checked before allocating.
- Strict HTTP/1.x parsing: CRLF only, no line folding, header-name and
  value validation, single `Host`, numeric single `Content-Length`,
  `Transfer-Encoding` refused (501), CL+TE rejected.
- One canonical, percent-decoded request path; `.`/`..`/`%2F`/`%5C`/
  control characters rejected.
- Bounded connections (503 when full); accept errors no longer end the
  server; accepted sockets forced to blocking mode (macOS/BSD).
- Panics in handlers/middleware become a 500.
- `Io`/`Internal` errors are logged, never returned to clients.
- Response header sanitising; escaped `Content-Disposition`;
  `FileStream::open_within` (path confinement); `nosniff` on downloads.
- Default security headers and `X-Request-Id` on every response.
- `Response::json` / `msgpack` no longer turn serialisation failure into a
  `200` with an empty/`null` body: they return a 500.

### Added
- `ServerConfig`, `Server::with_config`, `Server::api` (JSON-only
  production mode), `Server::configure`.
- `Request::query()`, `query_param`, `media_type`, `bearer_token`,
  `remote_addr`, `id`, `extensions`; `Request::new`.
- `Router::patch`, `stream_get`, `resource` (+ `Resource`), `Allow` header
  on 405, `Params::parse`.
- `ThulaniError`: `Unauthorized`, `Conflict`, `PayloadTooLarge`,
  `UnsupportedMediaType`, `Unprocessable`, `TooManyRequests`, and
  `Response(Box<Response>)` for plugins; the enum is now `#[non_exhaustive]`.
- Status codes 202, 408, 413, 414, 415, 417, 429, 431, 501, 503, 505.

### Changed
- ⚠ `Request` gained fields; build it with `Request::new(method, path)`.
- ⚠ `Request::from_stream(&stream, &ServerConfig)` returns `ParseError`.
- ⚠ `Router::dispatch(&mut Request)` (no more per-route request clone).
- ⚠ `req.path` no longer contains the query string (it is in
  `req.query_string`); routing is case-sensitive; `//` and a trailing `/`
  are collapsed.
- ⚠ Middleware `after` hooks now run in reverse order and only for
  middleware whose `before` ran.
