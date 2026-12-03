# Security policy

## Reporting a vulnerability

Please do not open a public issue. Use GitHub's private vulnerability
reporting on the affected repository ("Security" tab, "Report a
vulnerability"), with steps to reproduce and the affected versions.
You will get an answer within 7 days, and a fix or mitigation plan
before any public disclosure.

## Supported versions

| Crate | Supported |
|---|---|
| fornthulani 0.2.x | yes |
| fornthulani-plugin-orm 0.4.x | yes |
| fornthulani-gen 0.7.x | yes |
| other plugins, latest minor | yes |
| anything older | no, please upgrade |

## Production checklist

- `APP_ENV=production` (hardened JSON-only server mode, demo seeders and
  destructive migrations refused).
- Secrets (`JWT_SECRET`, `DATABASE_URL`, `CSRF_SECRET`, `API_KEY`) come from
  the environment or a secret manager, never from a committed file.
- `JWT_SECRET` is at least 32 random bytes and unique per environment.
- Database TLS: `sslmode=require` (PostgreSQL, feature `postgres-tls`) or
  `ssl-mode=VERIFY_IDENTITY` (MySQL / MariaDB, feature `mysql-tls`).
- Database user has only the privileges the app needs; migrations run with
  a separate, more privileged user if possible.
- `[cors] allowed_origins` lists exact origins, or stays empty.
- Run behind a TLS-terminating proxy; configure trusted proxies in the auth
  plugin so `X-Forwarded-For` is only honoured from them.
- `cargo audit` in CI.
