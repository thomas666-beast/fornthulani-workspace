mod app;
mod config;
mod controllers;
mod db;
mod jobs;
mod migrations;
mod models;
mod observers;
mod plugins;
mod policies;
mod requests;
mod routes;
mod seeders;
mod services;

use fornthulani::{Server, ServerConfig};

fn fail(e: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

fn main() -> std::io::Result<()> {
    let cfg = config::get();
    db::connect(cfg).map_err(fail)?;
    observers::register();
    policies::register();
    jobs::boot(cfg);

    // `cargo run -- migrate [--seed]`, `migrate:rollback [--step=N]`,
    // `migrate:status`, `migrate:fresh`, `db:seed [--class=Name]`,
    // `queue:work`, `queue:status`, `queue:failed`, `schedule:run`, ...
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("serve") => {}
        Some(c) if c.starts_with("migrate") || c.starts_with("db:") => {
            let destructive = matches!(
                c,
                "migrate:fresh" | "migrate:reset" | "migrate:refresh" | "migrate:rollback"
            );
            if destructive && cfg.server.production && !args.iter().any(|a| a == "--force") {
                eprintln!("refusing `{c}` in production: it deletes data (add --force)");
                std::process::exit(1);
            }
            let conn = fornthulani_plugin_orm::Db::get().map_err(fail)?;
            let out = migrations::migrator().command(&*conn, &args).map_err(fail)?;
            for line in out.lines {
                println!("{line}");
            }
            return Ok(());
        }
        Some(c) if c.starts_with("queue:") || c.starts_with("schedule:") => {
            plugins::logging::init_from_config(cfg);
            let schedule = jobs::schedule();
            if let Some(result) = fornthulani_plugin_jobs::cli::handle(&args, Some(&schedule)) {
                result.map_err(fail)?;
                return Ok(());
            }
            eprintln!("unknown command `{c}` (try: queue:work, queue:status, queue:failed, queue:retry, schedule:run, schedule:list)");
            std::process::exit(2);
        }
        Some(other) => {
            eprintln!("unknown command `{other}` (try: serve, migrate, migrate:status, db:seed, queue:work, schedule:run)");
            std::process::exit(2);
        }
    }

    let server_cfg = if cfg.server.production {
        ServerConfig::production()
    } else {
        ServerConfig::development()
    }
    .max_body_bytes(cfg.server.max_body_bytes)
    .api_only(true); // JSON errors and API security headers, also in development

    let jwt = plugins::auth::jwt();

    let server = Server::with_config(app::build_router(jwt.clone()), server_cfg)
        .with_app_config(cfg.clone());
    let server = plugins::register(server, jwt);

    let addr = format!("{}:{}", cfg.server.host, cfg.server.port);
    let mode = if cfg.server.production { "production" } else { "development" };
    println!("listening on http://{addr} ({mode})");
    server.run_blocking(&addr)
}
