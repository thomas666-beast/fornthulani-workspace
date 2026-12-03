# 18. Deployment

A fornthulani app compiles to **one small binary**. There is no PHP-FPM,
no runtime to install and no `vendor/` folder to upload. This chapter
shows a production checklist, a Dockerfile, a `docker-compose.yml` with
API, worker, scheduler and database, and a plain Linux server setup.

The examples use a project called `shop`. Replace it with your crate
name (the `name` in `Cargo.toml`).

## 18.1 Production checklist

| Do | Why |
|---|---|
| `APP_ENV=production` | strict secret checks at startup; destructive commands need `--force` |
| strong `JWT_SECRET` (`openssl rand -base64 32`) | startup refuses short secrets |
| real `DATABASE_URL`, not the example password | startup refuses the example password in production |
| `HOST=0.0.0.0` inside containers | otherwise the API only listens inside the container |
| `CORS_ALLOWED_ORIGINS` = your frontend only | never `*` for a private API |
| HTTPS in front (Caddy, Nginx, Traefik, a cloud load balancer), with HSTS | tokens must never travel in clear text |
| run `migrate` as its own step | never migrate automatically on every start |
| one `queue:work` per worker container | jobs survive restarts; add more workers when needed |
| exactly one scheduler | otherwise scheduled tasks run twice |
| `cargo audit` in CI | known security issues in dependencies |
| back up the database | and try a restore once |

## 18.2 Build a release binary

```bash
cargo build --release
ls -lh target/release/shop
```

Copy the binary, `fornthulani.toml` and a `storage/` folder to the
server. Secrets go into environment variables, not into files you commit.

## 18.3 Dockerfile

Put this `Dockerfile` in the project root:

```dockerfile
# ---- build ----
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked

# ---- run ----
FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /app app
WORKDIR /app
COPY --from=build /src/target/release/shop /app/shop
COPY fornthulani.toml /app/fornthulani.toml
RUN mkdir -p /app/storage/logs && chown -R app:app /app/storage
USER app

ENV APP_ENV=production HOST=0.0.0.0 PORT=8080
EXPOSE 8080
CMD ["/app/shop", "serve"]
```

And a `.dockerignore`, so secrets and build files stay out of the image:

```
target
.env
*.db
storage/logs
.git
```

Security notes: the container runs as a normal user (not root), and the
final image has no compiler and no source code.

## 18.4 docker-compose: API, worker, scheduler, database

`docker-compose.yml` (MariaDB here; PostgreSQL works the same way):

```yaml
x-app: &app
  build: .
  image: shop:latest
  environment:
    APP_ENV: production
    DATABASE_DRIVER: mysql
    DATABASE_URL: mysql://shop:${DB_PASSWORD}@db:3306/shop
    JWT_SECRET: ${JWT_SECRET}
    CORS_ALLOWED_ORIGINS: https://app.example.com
  depends_on:
    db:
      condition: service_healthy
  restart: unless-stopped

services:
  api:
    <<: *app
    command: ["/app/shop", "serve"]
    ports: ["127.0.0.1:8080:8080"]     # only the reverse proxy should reach it

  worker:
    <<: *app
    command: ["/app/shop", "queue:work"]

  scheduler:
    <<: *app
    command: ["sh", "-c", "while true; do /app/shop schedule:run; sleep 60; done"]

  migrate:
    <<: *app
    command: ["/app/shop", "migrate"]
    restart: "no"
    profiles: ["tools"]                # only runs when you ask for it

  db:
    image: mariadb:11
    environment:
      MARIADB_DATABASE: shop
      MARIADB_USER: shop
      MARIADB_PASSWORD: ${DB_PASSWORD}
      MARIADB_RANDOM_ROOT_PASSWORD: "1"
    volumes: ["dbdata:/var/lib/mysql"]
    healthcheck:
      test: ["CMD", "healthcheck.sh", "--connect", "--innodb_initialized"]
      interval: 5s
      retries: 20
    restart: unless-stopped

volumes:
  dbdata:
```

Put the secrets in a `.env` file next to `docker-compose.yml` (never
commit it):

```bash
DB_PASSWORD=$(openssl rand -base64 24)
JWT_SECRET=$(openssl rand -base64 32)
```

Remember: the database driver is chosen when you build (the `mysql`,
`postgres` or `sqlite` feature in `Cargo.toml`, see chapter 8), so
`DATABASE_DRIVER` must match it. The app tells you clearly at startup if
it does not.

Deploy:

```bash
docker compose build
docker compose run --rm migrate          # 1. update the database
docker compose up -d api worker scheduler   # 2. start everything
docker compose logs -f api               # watch the request log
```

Scale workers when the queue grows:

```bash
docker compose up -d --scale worker=3
docker compose exec api /app/shop queue:status
```

## 18.5 HTTPS with Caddy (simplest option)

Caddy gets and renews certificates automatically. `Caddyfile`:

```
api.example.com {
    header Strict-Transport-Security "max-age=31536000; includeSubDomains"
    reverse_proxy 127.0.0.1:8080
}
```

HTTPS is the proxy's job, so the HSTS header is set here too. The API
itself already sends `X-Content-Type-Options`, `X-Frame-Options`,
`Referrer-Policy`, `Content-Security-Policy` and `Cache-Control:
no-store` on every response.

To serve a Vue build and the API on one domain (no CORS needed):

```
example.com {
    header Strict-Transport-Security "max-age=31536000; includeSubDomains"
    handle_path /api/* {
        reverse_proxy 127.0.0.1:8080
    }
    handle {
        root * /srv/shop-web/dist
        try_files {path} /index.html
        file_server
    }
}
```

## 18.6 Without Docker: systemd

`/etc/systemd/system/shop.service`:

```ini
[Unit]
Description=shop API
After=network.target

[Service]
User=shop
WorkingDirectory=/opt/shop
EnvironmentFile=/etc/shop.env
ExecStart=/opt/shop/shop serve
Restart=always
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=/opt/shop/storage

[Install]
WantedBy=multi-user.target
```

Make a copy called `shop-worker.service` with
`ExecStart=/opt/shop/shop queue:work`, and add the scheduler to cron:

```
* * * * * cd /opt/shop && set -a && . /etc/shop.env && ./shop schedule:run
```

`/etc/shop.env` (readable by root and `shop` only, `chmod 640`):

```bash
APP_ENV=production
DATABASE_URL=postgres://shop:...@127.0.0.1/shop
JWT_SECRET=...
```

Update steps:

```bash
sudo systemctl stop shop-worker
cp target/release/shop /opt/shop/shop
cd /opt/shop && sudo -u shop env $(cat /etc/shop.env | xargs) ./shop migrate
sudo systemctl restart shop shop-worker
```

## 18.7 After deploying

```bash
curl -i https://api.example.com/hello   # 200, with security headers
BASE=https://api.example.com ./curl.sh  # the full smoke test
```

Check that the response has `Strict-Transport-Security` (from the proxy)
and `X-Content-Type-Options: nosniff` (from the API), that `/me`
without a token answers `401`, and that a request from a foreign origin
gets no CORS headers.

Next: [Large projects and microservices](19-large-projects.md).
