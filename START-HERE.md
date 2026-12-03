# Start here

1. Read [README.md](README.md) for the overview and quick start.
2. Follow the step-by-step guide in [docs/](docs/README.md). Chapter 1
   installs everything, chapter 2 builds a complete API in 10 minutes.
3. Install the CLI: `cargo install --path fornthulani-gen --force`.
4. Create an app: `fornthulani new shop --db sqlite|postgres|mysql`.
5. Upgrading an existing project? Read [CHANGELOG.md](CHANGELOG.md); breaking changes are listed first.

Check the whole workspace:

    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo test --workspace --all-features -- --test-threads=1

All of it builds, passes clippy with `-D warnings`, and passes the full test suite on
SQLite, PostgreSQL and MariaDB.
