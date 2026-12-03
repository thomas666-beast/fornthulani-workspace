# 1. Installation

You need three things: Rust, the `fornthulani` command, and (optionally) a
database server. SQLite needs nothing extra, so you can start with it and
switch later.

## 1.1 Install Rust

fornthulani needs **Rust 1.89 or newer** (edition 2024).

Linux and macOS:

```sh
$ curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
$ source "$HOME/.cargo/env"
$ rustc --version        # rustc 1.89.0 or newer
```

Windows: download and run `rustup-init.exe` from <https://rustup.rs>,
and accept the "Visual Studio C++ build tools" prompt.

Already have Rust? Update it:

```sh
$ rustup update stable
```

On Linux you also need a C compiler (SQLite is compiled from source):
`sudo apt install build-essential` (Debian/Ubuntu) or
`sudo dnf groupinstall "Development Tools"` (Fedora).

## 1.2 Install the `fornthulani` command

From the folder that contains this workspace (the one with `fornthulani/`,
`fornthulani-gen/`, `fornthulani-plugin-orm/`, ...):

```sh
$ cargo install --path fornthulani-gen --force
$ fornthulani --help
```

You should see the commands `new` and `generate` (aliases `g` and `make`).
Run the install again after you update the workspace.

> Where do generated apps find the framework? By default a new app expects
> the framework at `../fornthulani` (next to the app). If you create apps
> somewhere else, pass `--fornthulani-path /full/path/to/fornthulani`. Once the
> crates are published, `--fornthulani-version 0.2` uses crates.io instead.

## 1.3 Pick a database

| Database | Good for | What to install |
|---|---|---|
| SQLite | learning, small services, tests | nothing |
| PostgreSQL 12+ | most production APIs | a PostgreSQL server |
| MySQL 8+ / MariaDB 10.5+ | teams already using MySQL | a MySQL or MariaDB server |

Create a database and a user for PostgreSQL:

```sh
$ sudo -u postgres psql -c "CREATE USER shop WITH PASSWORD 'change-me';"
$ sudo -u postgres psql -c "CREATE DATABASE shop OWNER shop;"
```

For MySQL / MariaDB:

```sh
$ sudo mysql -e "CREATE DATABASE shop CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
                 CREATE USER 'shop'@'localhost' IDENTIFIED BY 'change-me';
                 GRANT ALL ON shop.* TO 'shop'@'localhost';"
```

Prefer Docker? One line each:

```sh
$ docker run -d --name pg -e POSTGRES_USER=shop -e POSTGRES_PASSWORD=change-me -p 5432:5432 postgres:16
$ docker run -d --name maria -e MARIADB_USER=shop -e MARIADB_PASSWORD=change-me \
    -e MARIADB_DATABASE=shop -e MARIADB_ROOT_PASSWORD=root -p 3306:3306 mariadb:11
```

## 1.4 Editor

Any editor works. VS Code with the **rust-analyzer** extension gives you
autocompletion, inline errors and "go to definition" into the framework,
which is the fastest way to learn the API.

## 1.5 Check everything

```sh
$ cd /tmp && fornthulani new hello --fornthulani-path /path/to/workspace/fornthulani
$ cd hello && cargo run
listening on http://127.0.0.1:8080 (development)
```

In a second terminal:

```sh
$ curl localhost:8080/hello
{"message":"hello, fornthulani","from":"fornthulani"}
```

The first build downloads and compiles dependencies and takes a minute or
two; later builds take seconds.

Next: [Your first API in 10 minutes](02-first-project.md).
