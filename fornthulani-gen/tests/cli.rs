//! Drives the real binary in a temp directory.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_fornthulani")
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fth-gen-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(bin())
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap_or_else(|_| panic!("missing {rel}"))
}

#[test]
fn orm_app_and_resource() {
    let dir = tmp("orm");
    let out = run(&dir, &["generate", "app", "demo", "--orm"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let app = dir.join("demo");

    assert!(read(&app, "Cargo.toml").contains("fornthulani-plugin-orm"));
    assert!(read(&app, "src/migrations/mod.rs").contains("fornthulani:migration-list"));

    let out = run(
        &app,
        &[
            "generate",
            "resource",
            "Post",
            "title:string",
            "body:text?",
            "published:bool",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    assert!(read(&app, "src/models/post.rs").contains("pub struct Post"));
    assert!(read(&app, "src/requests/post.rs").contains("StorePost"));
    assert!(read(&app, "src/controllers/post.rs").contains("pub fn store"));
    assert!(read(&app, "src/routes/post.rs").contains("\"/posts\""));
    assert!(read(&app, "src/models/mod.rs").contains("pub mod post;"));
    assert!(read(&app, "src/routes/mod.rs").contains("post::register(router);"));

    let migs = read(&app, "src/migrations/mod.rs");
    assert!(migs.contains("create_posts_table"));
    assert!(migs.contains("::up,"));
    // marker comments are kept so more migrations can be added
    assert!(migs.contains("fornthulani:migration-list"));

    // a duplicate is refused
    let out = run(&app, &["generate", "resource", "Post", "title:string"]);
    assert!(!out.status.success());
}

#[test]
fn model_requires_orm_project_and_valid_fields() {
    let dir = tmp("plain");
    assert!(run(&dir, &["generate", "app", "plain"]).status.success());
    let app = dir.join("plain");
    let out = run(&app, &["generate", "model", "Post", "title:string"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("ORM"));

    let dir = tmp("orm2");
    assert!(
        run(&dir, &["generate", "app", "demo2", "--orm"])
            .status
            .success()
    );
    let app = dir.join("demo2");
    for bad in ["id:integer", "type:string", "x:blob", "Bad:string"] {
        let out = run(&app, &["generate", "model", "Thing", bad]);
        assert!(!out.status.success(), "{bad}");
    }
    assert!(!app.join("src/models/thing.rs").exists());
}

#[test]
fn plugin_template_matches_the_middleware_trait() {
    let dir = tmp("plugin");
    assert!(run(&dir, &["generate", "app", "p"]).status.success());
    let app = dir.join("p");
    assert!(run(&app, &["generate", "plugin", "audit"]).status.success());
    let src = read(&app, "src/plugins/audit.rs");
    assert!(src.contains("Result<Option<Response>, ThulaniError>"));
    assert!(src.contains("fn after(&self, _req: &Request, _resp: &mut Response)"));
}

#[test]
fn path_like_names_cannot_escape() {
    let dir = tmp("escape");
    assert!(run(&dir, &["generate", "app", "e"]).status.success());
    let app = dir.join("e");
    let _ = run(&app, &["generate", "controller", "../../evil"]);
    // refused: a name can never point outside src/
    assert!(!dir.join("evil.rs").exists());
    assert!(!app.join("evil.rs").exists());
}

#[test]
fn new_mysql_app_keeps_secrets_out_of_git() {
    let dir = tmp("mysql");
    let out = run(&dir, &["new", "shop", "--db", "mysql"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let app = dir.join("shop");

    let cargo = read(&app, "Cargo.toml");
    assert!(cargo.contains("\"mysql\""));
    assert!(!cargo.contains("\"postgres\""));
    assert!(cargo.contains("edition = \"2024\""));

    let toml = read(&app, "fornthulani.toml");
    assert!(toml.contains("driver = \"mysql\""));
    assert!(
        !toml.contains("jwt_secret"),
        "secrets must not live in fornthulani.toml"
    );

    let env = read(&app, ".env");
    let jwt = env
        .lines()
        .find_map(|l| l.strip_prefix("JWT_SECRET="))
        .expect("JWT_SECRET in .env");
    assert!(jwt.len() >= 32);

    let ignore = read(&app, ".gitignore");
    assert!(ignore.lines().any(|l| l.trim() == ".env"));
    assert!(!read(&app, ".env.example").contains(jwt));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(app.join(".env"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, ".env must be private");
    }
}

#[test]
fn g_alias_and_unique_secrets() {
    let dir = tmp("alias");
    assert!(run(&dir, &["new", "a1", "--db", "sqlite"]).status.success());
    assert!(run(&dir, &["g", "app", "a2", "--orm"]).status.success());
    let s1 = read(&dir.join("a1"), ".env");
    let s2 = read(&dir.join("a2"), ".env");
    assert_ne!(s1, s2, "each project gets fresh secrets");
    let out = run(&dir.join("a1"), &["g", "resource", "Tag", "name:string"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(read(&dir.join("a1"), "src/migrations/mod.rs").contains("Migration::new("));
}

#[test]
fn jobs_policies_and_observers() {
    let dir = tmp("extras");
    let ok = |out: std::process::Output| {
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    ok(run(&dir, &["new", "shop", "--db", "postgres"]));
    let app = dir.join("shop");

    // wired in by `new`
    let cargo = read(&app, "Cargo.toml");
    assert!(cargo.contains("fornthulani-plugin-jobs"));
    assert!(cargo.contains("features = [\"postgres\"], default-features = false"));
    assert!(cargo.contains("fornthulani-plugin-policy"));
    let main = read(&app, "src/main.rs");
    assert!(main.contains("observers::register();"));
    assert!(main.contains("policies::register();"));
    assert!(main.contains("fornthulani_plugin_jobs::cli::handle"));
    assert!(read(&app, "src/migrations/mod.rs").contains("fornthulani_plugin_jobs::migrations()"));
    assert!(read(&app, "fornthulani.toml").contains("[jobs]"));

    // g job
    ok(run(&app, &["g", "job", "SendInvoice"]));
    let jobs = read(&app, "src/jobs/mod.rs");
    assert!(jobs.contains("pub mod send_invoice;"));
    assert!(jobs.contains("jobs::register::<send_invoice::SendInvoice>();"));
    assert!(
        read(&app, "src/jobs/send_invoice.rs")
            .contains("const NAME: &'static str = \"send_invoice\";")
    );
    assert!(
        !run(&app, &["g", "job", "SendInvoice"]).status.success(),
        "duplicate"
    );

    // g resource --owned also writes the policy
    ok(run(
        &app,
        &["g", "resource", "Order", "total:float", "--owned"],
    ));
    let pol = read(&app, "src/policies/order_policy.rs");
    assert!(pol.contains("impl Policy<User, Order> for OrderPolicy"));
    assert!(pol.contains("user.id == Some(item.user_id)"));
    assert!(read(&app, "src/policies/mod.rs").contains("Gate::policy(order_policy::OrderPolicy);"));
    let ctrl = read(&app, "src/controllers/order.rs");
    assert!(ctrl.contains("policies::authorize(req, Ability::Update, &item)?;"));
    assert!(ctrl.contains("force_create(&attrs)"));
    let model = read(&app, "src/models/order.rs");
    assert!(model.contains("pub user_id: i64,"));
    assert!(model.contains("FILLABLE: &'static [&'static str] = &[\"total\"];"));

    // g policy needs the model; suffix is optional
    assert!(!run(&app, &["g", "policy", "Invoice"]).status.success());
    assert!(
        !run(&app, &["g", "policy", "OrderPolicy"]).status.success(),
        "exists"
    );

    // g observer
    ok(run(&app, &["g", "observer", "OrderObserver"]));
    let obs = read(&app, "src/observers/mod.rs");
    assert!(obs.contains("pub mod order_observer;"));
    assert!(obs.contains("crate::models::order::Order::observe(order_observer::OrderObserver);"));
    assert!(read(&app, "src/observers/order_observer.rs").contains("fn created(&self"));
    assert!(
        !run(&app, &["g", "observer", "Ghost"]).status.success(),
        "no model"
    );
}

#[test]
fn migrations_made_in_the_same_second_keep_their_order() {
    let dir = tmp("order");
    assert!(
        run(&dir, &["new", "shop", "--db", "sqlite"])
            .status
            .success()
    );
    let app = dir.join("shop");
    // generated back to back, usually within one second
    for args in [
        &["g", "resource", "Category", "name:string"][..],
        &[
            "g",
            "resource",
            "Product",
            "category_id:foreign",
            "price:decimal",
        ][..],
        &["g", "migration", "add_sku_to_products"][..],
    ] {
        let out = run(&app, args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let mut names: Vec<String> = std::fs::read_dir(app.join("src/migrations"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('m') && n != "mod.rs")
        .collect();
    names.sort();
    let stamps: Vec<&str> = names.iter().map(|n| &n[1..15]).collect();
    let mut unique = stamps.clone();
    unique.dedup();
    assert_eq!(stamps.len(), unique.len(), "{names:?}");
    let pos = |part: &str| names.iter().position(|n| n.contains(part)).unwrap();
    assert!(pos("create_categories") < pos("create_products"));
    assert!(pos("create_products") < pos("add_sku_to_products"));
    let product = read(
        &app,
        &format!("src/migrations/{}", names[pos("create_products")]),
    );
    assert!(product.contains("t.foreign_id(\"category_id\").constrained(\"categories\");"));
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = run(dir, args);
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn folders_group_routes_and_share_the_model() {
    let dir = tmp("folders");
    ok(&dir, &["new", "demo", "--orm"]);
    let app = dir.join("demo");

    let out = ok(&app, &["g", "resource", "admin/Order", "total:decimal"]);
    assert!(out.contains("/admin/orders"), "{out}");
    let out = ok(&app, &["g", "resource", "user/Order", "total:decimal"]);
    assert!(out.contains("reuses model Order"), "{out}");
    ok(
        &app,
        &["g", "resource", "admin/shop/Product", "name:string"],
    );
    ok(&app, &["g", "route", "admin/stats"]);
    ok(&app, &["g", "controller", "admin/reports"]);
    ok(&app, &["g", "service", "billing/invoice"]);
    ok(&app, &["g", "request", "api/v1/Order", "total:decimal"]);

    // One shared model, table and policy.
    assert!(read(&app, "src/models/order.rs").contains("\"orders\""));
    assert!(read(&app, "src/models/mod.rs").contains("pub mod order;\n"));
    assert!(!app.join("src/models/admin").exists());
    assert!(app.join("src/policies/order_policy.rs").exists());

    // Modules chain: controllers::admin::order, requests::admin::order.
    assert!(read(&app, "src/controllers/mod.rs").contains("pub mod admin;\n"));
    let admin_ctrl = read(&app, "src/controllers/admin/mod.rs");
    for m in ["order", "shop", "stats", "reports"] {
        assert!(
            admin_ctrl.contains(&format!("pub mod {m};\n")),
            "{admin_ctrl}"
        );
    }
    let c = read(&app, "src/controllers/admin/order.rs");
    assert!(c.contains("use crate::requests::admin::order::{StoreOrder, UpdateOrder};"));
    assert!(c.contains("use crate::models::order::"));
    assert!(read(&app, "src/requests/api/v1/mod.rs").contains("pub mod order;"));
    assert!(read(&app, "src/services/billing/mod.rs").contains("pub mod invoice;"));

    // Routes: one group per folder, registered once, names with the folder.
    let top = read(&app, "src/routes/mod.rs");
    assert_eq!(top.matches("admin::register(router);").count(), 1, "{top}");
    assert_eq!(top.matches("user::register(router);").count(), 1, "{top}");
    let admin = read(&app, "src/routes/admin/mod.rs");
    assert!(admin.contains("router.group(\"/admin\""), "{admin}");
    for m in ["order", "shop", "stats"] {
        assert!(
            admin.contains(&format!("{m}::register(router);")),
            "{admin}"
        );
    }
    assert!(read(&app, "src/routes/admin/shop/mod.rs").contains("router.group(\"/shop\""));
    let r = read(&app, "src/routes/admin/order.rs");
    assert!(r.contains("use crate::controllers::admin::order;"));
    assert!(r.contains("router.get(\"/orders\", order::index).name(\"admin.orders.index\")"));
    let s = read(&app, "src/routes/admin/stats.rs");
    assert!(s.contains("router.get(\"/stats\", stats::stats).name(\"admin.stats\")"));
    assert!(read(&app, "src/routes/user/order.rs").contains("\"user.orders.index\""));

    // Generating the same thing twice fails and changes nothing.
    let before = read(&app, "src/routes/admin/mod.rs");
    assert!(
        !run(&app, &["g", "resource", "admin/Order", "total:decimal"])
            .status
            .success()
    );
    assert_eq!(before, read(&app, "src/routes/admin/mod.rs"));
}

#[test]
fn folders_are_refused_where_they_make_no_sense() {
    let dir = tmp("folders-bad");
    ok(&dir, &["new", "demo", "--orm"]);
    let app = dir.join("demo");
    for args in [
        &["g", "model", "admin/Order", "total:decimal"][..],
        &["g", "migration", "admin/add_x"],
        &["g", "job", "admin/SendMail"],
        &["g", "policy", "admin/Order"],
        &["g", "observer", "admin/Order"],
        &["g", "plugin", "admin/tenant"],
        &["g", "controller", "a/b/c/d/e"],
        &["g", "controller", "admin//orders"],
        &["g", "controller", "../orders"],
        &["g", "controller", "/orders"],
    ] {
        let out = run(&app, args);
        assert!(!out.status.success(), "{args:?} should fail");
    }
    // A flat `admin.rs` blocks an `admin/` folder (and the other way round).
    ok(&app, &["g", "controller", "admin"]);
    assert!(
        !run(&app, &["g", "controller", "admin/orders"])
            .status
            .success()
    );
    ok(&app, &["g", "controller", "shop/orders"]);
    assert!(!run(&app, &["g", "controller", "shop"]).status.success());
    assert!(!app.join("src/controllers/admin").exists());
}
