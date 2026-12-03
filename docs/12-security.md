# 12. Security

Security is built in, so the easy way is also the safe way. This chapter
explains what the framework does for you, what you still have to do, and
gives a checklist for going live.

## 12.1 What you get without doing anything

### HTTP

- A strict HTTP/1.1 parser: no header folding, one `Host`, one numeric
  `Content-Length`, `Transfer-Encoding` refused. This closes the usual
  request smuggling tricks.
- Limits on the request line (414), headers (431), body (413, checked
  **before** reading it), and deadlines for headers and body, so slow
  clients (slowloris) can not hold connections open.
- A connection limit: extra connections get a fast `503` instead of
  bringing the server down.
- Clean paths: `..`, encoded slashes and control characters are refused
  before routing.
- A panic in your controller becomes a `500`; the server keeps running.
- Security headers on every response: `X-Content-Type-Options: nosniff`,
  `Referrer-Policy`, `X-Frame-Options`, `Cross-Origin-Resource-Policy`,
  `Cache-Control: no-store` and a locked-down `Content-Security-Policy`
  (API mode), plus `X-Request-Id`.
- Errors: a 500 never shows internal details. Only "Internal Server Error"
  goes to the client; the cause goes to the log with the request id.

### Data

- Every value is a bound parameter. Raw SQL fragments must be
  `&'static str` literals, so request data can not become SQL text.
- `FILLABLE` is empty by default: nothing is mass-assigned unless you
  list it. `validated()` drops undeclared fields too.
- `HIDDEN` columns (`password_hash`) never appear in JSON.
- `per_page` is capped at 100 and `sort` must be in an allow-list.
- An `UPDATE` or `DELETE` without `WHERE` is refused.
- MySQL sessions run in strict mode (`NO_BACKSLASH_ESCAPES`, `#` comments
  refused, local file loading disabled).

### Auth

- Argon2id password hashing with a limit on parallel hashes (no memory
  exhaustion), and the same timing for unknown emails.
- JWT: algorithm pinned to HS256 (`none` and others refused), expiry
  required, issuer and audience checked, 32-byte minimum secret.
- Login rate limit (5 per minute per IP) and a global rate limit
  (300 per minute per IP), with `Retry-After` headers.
- Policies deny by default.

### Generated projects

- Random secrets per project in `.env` (mode `0600`, gitignored).
- Startup fails with a weak `JWT_SECRET`.
- CORS is closed until you list origins.
- Destructive database commands and demo seeders are refused in production.

## 12.2 What you have to do

The framework can not know your business rules. These are on you:

1. **Authorize every write.** Use `policies::authorize` in every
   controller that changes data (the generator does it for you).
2. **Filter lists by user** where data is private (chapter 11.6).
3. **Set owner fields from the token**, never from the body
   (`--owned` does this).
4. **Validate every input** with `req.validated()`.
5. **Do not put secrets into 4xx messages, logs or tokens.**
6. **Keep `HIDDEN` up to date** when you add sensitive columns
   (`api_token`, `reset_code`, `iban`).
7. **Write tests for your policies** (chapter 17).

## 12.3 Common attacks and the answer

| Attack | Protection |
|---|---|
| SQL injection | bound parameters, `&'static str` raw SQL, `sort_by` allow-list |
| Mass assignment (`"is_admin": true`) | `FILLABLE` + `validated()` only returns declared fields |
| IDOR (`GET /invoices/43` of another user) | policies, `DenyAsNotFound`, filtered lists |
| Brute force login | rate limit, Argon2id, short tokens |
| User enumeration | same answer and timing for unknown emails |
| Token forgery | HS256 pinned, 32-byte secret, `exp`/`iss`/`aud` checks |
| Request smuggling | strict parser, `Transfer-Encoding` refused |
| Slowloris / big bodies | deadlines, size limits checked before reading |
| Path traversal | clean paths, `FileStream::open_within` |
| ReDoS | linear-time regex engine in validation |
| XSS via the API | JSON only, `nosniff`, strict CSP; escape output in the frontend |
| CSRF | bearer tokens are not sent automatically by browsers; for cookie sessions use `Csrf` |
| Leaking stack traces | 500 body is always generic |

## 12.4 Secrets

- Keep them in `.env` locally and in your platform's secret store in
  production (Docker secrets, Kubernetes secrets, a vault).
- Use different secrets for development, staging and production.
- Rotate `JWT_SECRET` with `Jwt::previous_key` (chapter 10.6) so users stay
  logged in during the switch.
- If a secret was committed by mistake: rotate it. Removing it from git
  history is not enough.

## 12.5 Going live checklist

- [ ] `APP_ENV=production`
- [ ] new `JWT_SECRET`, `CSRF_SECRET`, `API_KEY` (`openssl rand -base64 32`)
- [ ] database user with only the rights the app needs (no `SUPER`, no `CREATE DATABASE`)
- [ ] database TLS: `sslmode=require` (PostgreSQL, feature `postgres-tls`) or
      `ssl-mode=VERIFY_IDENTITY` (MySQL/MariaDB, feature `mysql-tls`)
- [ ] HTTPS in front (nginx, Caddy, a cloud load balancer); the app listens
      on a private interface
- [ ] trusted proxy set for the rate limiter (`ClientIp::trust_proxy`), or
      every client looks like the proxy
- [ ] `[cors] allowed_origins` lists only your frontend
- [ ] backups of the database, and a restore you have tried
- [ ] `cargo audit` in your CI (`cargo install cargo-audit`; the framework CI runs it too)
- [ ] logs are collected and the log files are not public

Report a vulnerability in the framework privately; see
[SECURITY.md](../SECURITY.md).

Next: [Observers and model events](13-observers.md).
