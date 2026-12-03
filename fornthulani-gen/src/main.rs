use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use clap::{Parser, Subcommand, ValueEnum};
use std::fs;
use std::path::{Path, PathBuf};

mod names;
mod templates;

use names::{Field, parse_fields, pascal, plural, snake, timestamp_now};
use templates::app::{DbKind, Secrets};
use templates::extras::{self, PolicyMode};
use templates::{ThulaniDep, app, controller, orm, package, plugin, route, service};

#[derive(Parser)]
#[command(name = "fornthulani", version, about = "fornthulani project generator")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a new API project: `fornthulani new shop --db mysql`.
    New(NewApp),
    /// Add code to the current project: `fornthulani g resource Post title:string`.
    #[command(visible_alias = "g", visible_alias = "make")]
    Generate {
        #[command(subcommand)]
        what: Generate,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum DbArg {
    Sqlite,
    Postgres,
    #[value(alias = "mariadb")]
    Mysql,
}

impl From<DbArg> for DbKind {
    fn from(d: DbArg) -> Self {
        match d {
            DbArg::Sqlite => DbKind::Sqlite,
            DbArg::Postgres => DbKind::Postgres,
            DbArg::Mysql => DbKind::Mysql,
        }
    }
}

#[derive(clap::Args)]
struct NewApp {
    /// Crate name (a-z, 0-9, '-', '_').
    name: String,

    /// Add the ORM, migrations, validation and JWT auth on this database.
    #[arg(long, value_enum)]
    db: Option<DbArg>,

    /// Same as `--db sqlite`.
    #[arg(long, conflicts_with = "db")]
    orm: bool,

    /// Depend on a local checkout (default: ../fornthulani).
    #[arg(long, conflicts_with = "fornthulani_version")]
    fornthulani_path: Option<String>,

    /// Depend on crates.io instead, e.g. `0.2`, or `latest` to ask
    /// crates.io for the newest version of every fornthulani crate.
    #[arg(long, conflicts_with = "fornthulani_path")]
    fornthulani_version: Option<String>,
}

#[derive(Subcommand)]
enum Generate {
    /// Same as `fornthulani new`.
    App(NewApp),

    /// GET /<name> route + controller. Folders: `route admin/stats` -> GET /admin/stats.
    Route { name: String },
    /// A controller file only. Folders: `controller admin/reports`.
    Controller { name: String },
    /// A service (business logic, no HTTP). Folders: `service billing/invoice`.
    Service { name: String },
    /// A middleware plugin.
    Plugin { name: String },

    /// Model + migration (database apps). Fields: `title:string body:text?`.
    Model {
        name: String,
        #[arg(value_name = "FIELD")]
        fields: Vec<String>,
    },
    /// An empty migration (database apps).
    Migration { name: String },
    /// Store/Update validation requests (database apps). Folders: `request admin/Order ...`.
    Request {
        name: String,
        #[arg(value_name = "FIELD")]
        fields: Vec<String>,
    },
    /// Model + migration + validation + CRUD controller + JWT-protected routes.
    /// Types: string, text, email, integer, bigint, float, decimal, bool, date,
    /// datetime, json, uuid, foreign (`author_id:foreign` -> authors.id); `?` = nullable.
    /// Folders: `resource admin/Order ...` -> /admin/orders, grouped under `/admin`;
    /// the model, table and policy are shared (created once, then reused).
    Resource {
        name: String,
        #[arg(value_name = "FIELD")]
        fields: Vec<String>,
        /// Add a `user_id` owner column: set from the token on create,
        /// only the owner may update or delete.
        #[arg(long)]
        owned: bool,
    },
    /// A background job in src/jobs, registered with the worker (database apps).
    Job { name: String },
    /// An authorization policy for a model, e.g. `policy Post` (database apps).
    Policy { name: String },
    /// A model observer (created, updated, deleted, ...), e.g. `observer Post`.
    Observer { name: String },
    /// A standalone, publishable plugin crate.
    Package {
        name: String,

        #[arg(long)]
        path: Option<String>,

        #[arg(long, conflicts_with = "fornthulani_path")]
        fornthulani_version: Option<String>,

        #[arg(long, conflicts_with = "fornthulani_version", hide = true)]
        fornthulani_path: Option<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::New(a) => new_app(a),
        Command::Generate { what } => match what {
            Generate::App(a) => new_app(a),
            Generate::Route { name } => generate_route(&name),
            Generate::Controller { name } => generate_controller(&name),
            Generate::Plugin { name } => generate_plugin(&name),
            Generate::Service { name } => generate_service(&name),
            Generate::Model { name, fields } => generate_model(&name, &fields),
            Generate::Migration { name } => generate_migration(&name),
            Generate::Request { name, fields } => generate_request(&name, &fields),
            Generate::Resource {
                name,
                fields,
                owned,
            } => generate_resource(&name, &fields, owned),
            Generate::Job { name } => generate_job(&name),
            Generate::Policy { name } => generate_policy(&name, PolicyMode::Strict, true),
            Generate::Observer { name } => generate_observer(&name),
            Generate::Package {
                name,
                path,
                fornthulani_version,
                fornthulani_path,
            } => generate_package(&name, path, fornthulani_version, fornthulani_path),
        },
    }
}

fn random_secret() -> String {
    let mut buf = [0u8; 32];
    getrandom::getrandom(&mut buf).expect("OS RNG");
    URL_SAFE_NO_PAD.encode(buf)
}

/// Used when `--fornthulani-version latest` cannot reach crates.io.
const FALLBACK_CORE_VERSION: &str = "0.2";

fn new_app(a: NewApp) -> Result<()> {
    let latest = a.fornthulani_version.as_deref() == Some("latest");
    let dep = match (a.fornthulani_path, a.fornthulani_version) {
        (Some(p), None) => ThulaniDep::Path(p),
        (None, Some(_)) if latest => ThulaniDep::Version(FALLBACK_CORE_VERSION.to_string()),
        (None, Some(v)) => ThulaniDep::Version(v),
        (None, None) => ThulaniDep::Path("../fornthulani".to_string()),
        _ => unreachable!("clap prevents this"),
    };
    let db = match (a.db, a.orm) {
        (Some(d), _) => Some(d.into()),
        (None, true) => Some(DbKind::Sqlite),
        (None, false) => None,
    };
    let name = a.name.clone();
    generate_app(&a.name, dep, db)?;
    if latest {
        use_latest_versions(Path::new(&name))?;
    }
    Ok(())
}

/// Rewrites every `fornthulani*` dependency in `<root>/Cargo.toml` to the
/// newest version on crates.io (asked through `cargo search`, so Cargo's own
/// registry settings and proxy apply). A crate that cannot be found keeps
/// the version the generator ships with, and a warning is printed.
fn use_latest_versions(root: &Path) -> Result<()> {
    let path = root.join("Cargo.toml");
    let toml = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let mut out = String::with_capacity(toml.len());
    for line in toml.split_inclusive('\n') {
        out.push_str(&latest_line(line).unwrap_or_else(|| line.to_string()));
    }
    fs::write(&path, out)?;
    Ok(())
}

/// `fornthulani-plugin-orm = { version = "0.4", ... }` -> same line with the
/// newest version, or `None` to keep the line as it is.
fn latest_line(line: &str) -> Option<String> {
    let (krate, rest) = line.split_once(" = ")?;
    let krate = krate.trim();
    if !krate.starts_with("fornthulani") {
        return None;
    }
    let start = match rest.find("version = \"") {
        Some(i) => i + "version = \"".len(),
        None if rest.starts_with('"') => 1,
        None => return None,
    };
    let len = rest[start..].find('"')?;
    let old = &rest[start..start + len];
    match latest_version(krate) {
        Some(new) => {
            println!("  {krate} = {new} (latest)");
            let rest = format!("{}{new}{}", &rest[..start], &rest[start + len..]);
            Some(format!("{krate} = {rest}"))
        }
        None => {
            eprintln!("warning: could not get the latest {krate} from crates.io, keeping {old}");
            None
        }
    }
}

/// Newest published version of `krate`, from `cargo search`.
fn latest_version(krate: &str) -> Option<String> {
    let out = std::process::Command::new("cargo")
        .args(["search", krate, "--limit", "20", "--color", "never"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let prefix = format!("{krate} = \"");
    String::from_utf8_lossy(&out.stdout).lines().find_map(|l| {
        let v = l.strip_prefix(&prefix)?.split('"').next()?;
        // Only plain versions (1.2.3, 1.2.3-beta.1) are written into Cargo.toml.
        let ok = !v.is_empty()
            && v.chars().next()?.is_ascii_digit()
            && v.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        ok.then(|| v.to_string())
    })
}

fn generate_app(name: &str, dep: ThulaniDep, db: Option<DbKind>) -> Result<()> {
    if !is_valid_crate_name(name) {
        bail!("`{name}` is not a valid crate name (a-z, 0-9, '-', '_')");
    }
    let root = PathBuf::from(name);
    if root.exists() {
        bail!("`{name}` already exists");
    }

    let jwt_secret = random_secret();
    let csrf_secret = random_secret();
    let api_key = format!("fth_{}", random_secret());

    let secrets = Secrets {
        jwt: &jwt_secret,
        csrf: &csrf_secret,
        api_key: &api_key,
    };
    for (rel, content) in app::files(name, &dep, db, &secrets) {
        write_file(&root, &rel, &content)?;
    }
    restrict_permissions(&root.join(".env"));
    init_git(&root)?;

    match db {
        Some(d) => println!("created {name} (API + {} + auth + logging)", d.driver()),
        None => println!("created {name} (API + logging)"),
    }
    println!();
    println!("  cd {name}");
    if let Some(d) = db {
        if d != DbKind::Sqlite {
            println!("  # set DATABASE_URL in .env");
        }
        println!("  cargo run -- migrate --seed");
    }
    println!("  cargo run");
    println!();
    if db.is_some() {
        println!("  secrets (JWT, CSRF, API key) were written to .env, which is gitignored");
    }
    Ok(())
}

fn generate_package(
    name: &str,
    path: Option<String>,
    fornthulani_version: Option<String>,
    fornthulani_path: Option<String>,
) -> Result<()> {
    // `tenant`, `fornthulani-plugin-tenant` and `fornthulani_plugin_tenant`
    // all mean the crate `fornthulani-plugin-tenant`.
    no_folder(name, "package")?;
    let short = name
        .strip_prefix("fornthulani-plugin-")
        .or_else(|| name.strip_prefix("fornthulani_plugin_"))
        .unwrap_or(name);
    let snake = sanitize_ident(short)?;
    let pascal = pascal(&snake);
    let krate = format!("fornthulani-plugin-{}", snake.replace('_', "-"));

    let root = match path {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(&krate),
    };
    if root.exists() {
        bail!("`{}` already exists", root.display());
    }

    let dep = match (fornthulani_path, fornthulani_version) {
        (Some(p), _) => format!("path = \"{p}\""),
        (None, Some(v)) => format!("version = \"{v}\""),
        (None, None) => "path = \"../fornthulani\", version = \"0.2.0\"".to_string(),
    };

    for (rel, content) in package::files(&pascal, &snake, &krate, &dep) {
        write_file(&root, Path::new(&rel), &content)?;
    }
    init_git(&root)?;

    println!("created {}", root.display());
    println!();
    println!("  cd {}", root.display());
    println!("  cargo test");
    println!("  cargo publish --dry-run");
    Ok(())
}

fn generate_route(name: &str) -> Result<()> {
    let root = project_root()?;
    let p = ModPath::parse(name)?;
    check_free(&root, "controllers", &p, "controller")?;
    check_free(&root, "routes", &p, "route")?;
    check_route_groups(&root, &p)?;
    write_file(
        &root,
        &p.file("routes"),
        &route::file(&p.module(), &p.leaf, &p.dotted()),
    )?;
    write_file(&root, &p.file("controllers"), &controller::file(&p.leaf))?;
    register_route(&root, &p)?;
    declare_mods(&root, "controllers", &p)?;
    println!("added route {} -> GET /{}", p.dotted(), p.url(&p.leaf));
    Ok(())
}

fn generate_controller(name: &str) -> Result<()> {
    let root = project_root()?;
    let p = ModPath::parse(name)?;
    check_free(&root, "controllers", &p, "controller")?;
    write_file(&root, &p.file("controllers"), &controller::file(&p.leaf))?;
    declare_mods(&root, "controllers", &p)?;
    println!("added controller {}", p.file("controllers").display());
    Ok(())
}

fn generate_plugin(name: &str) -> Result<()> {
    no_folder(name, "plugin")?;
    let root = project_root()?;
    let mod_name = sanitize_ident(name)?;
    let rel = PathBuf::from("src/plugins").join(format!("{mod_name}.rs"));
    if root.join(&rel).exists() {
        bail!("plugin `{mod_name}` already exists");
    }
    write_file(&root, &rel, &plugin::file(&mod_name))?;
    append_mod(&root.join("src/plugins/mod.rs"), &mod_name)?;
    println!("added plugin {mod_name}");
    Ok(())
}

fn generate_service(name: &str) -> Result<()> {
    let root = project_root()?;
    let p = ModPath::parse(name)?;
    check_free(&root, "services", &p, "service")?;
    write_file(&root, &p.file("services"), &service::file(&p.leaf))?;
    declare_mods(&root, "services", &p)?;
    println!("added service {}", p.file("services").display());
    Ok(())
}

/// A name with optional folders: `orders`, `admin/orders`, `admin/shop/orders`.
/// Flat names (no `/`) give exactly the files and modules they always did.
struct ModPath {
    folders: Vec<String>,
    leaf: String,
}

const MAX_FOLDERS: usize = 3;

impl ModPath {
    fn parse(name: &str) -> Result<Self> {
        let parts: Vec<&str> = name.split(['/', '\\']).collect();
        if parts.iter().any(|s| s.trim().is_empty()) {
            bail!("`{name}`: empty folder name (write it like `admin/orders`)");
        }
        if parts.len() > MAX_FOLDERS + 1 {
            bail!("`{name}`: at most {MAX_FOLDERS} folders");
        }
        let mut segs = Vec::with_capacity(parts.len());
        for s in parts {
            // `..`, `.` and anything else that is not an identifier is
            // refused here, so a name can never point outside src/.
            segs.push(sanitize_ident(s)?);
        }
        let leaf = segs.pop().expect("at least one part");
        Ok(Self {
            folders: segs,
            leaf,
        })
    }

    fn is_flat(&self) -> bool {
        self.folders.is_empty()
    }

    /// `src/<base>/admin/orders.rs`
    fn file(&self, base: &str) -> PathBuf {
        self.dir(base, self.folders.len())
            .join(format!("{}.rs", self.leaf))
    }

    /// `src/<base>` plus the first `depth` folders.
    fn dir(&self, base: &str, depth: usize) -> PathBuf {
        let mut d = PathBuf::from("src").join(base);
        for f in &self.folders[..depth] {
            d.push(f);
        }
        d
    }

    /// Rust path below `crate::<base>`: `admin::orders`.
    fn module(&self) -> String {
        self.module_of(&self.leaf)
    }

    fn module_of(&self, leaf: &str) -> String {
        let mut s = String::new();
        for f in &self.folders {
            s.push_str(f);
            s.push_str("::");
        }
        s.push_str(leaf);
        s
    }

    /// Route name: `admin.orders`.
    fn dotted(&self) -> String {
        self.dotted_of(&self.leaf)
    }

    fn dotted_of(&self, last: &str) -> String {
        let mut s = String::new();
        for f in &self.folders {
            s.push_str(f);
            s.push('.');
        }
        s.push_str(last);
        s
    }

    /// URL without the leading `/`: `admin/orders`.
    fn url(&self, last: &str) -> String {
        let mut s = String::new();
        for f in &self.folders {
            s.push_str(f);
            s.push('/');
        }
        s.push_str(last);
        s
    }
}

/// Refuse names whose folders the command does not support (models,
/// migrations, policies, ... are shared by the whole app and stay flat).
fn no_folder(name: &str, what: &str) -> Result<()> {
    if name.contains('/') || name.contains('\\') {
        bail!(
            "`g {what}` does not take a folder (`{name}`): {what}s are shared by the whole app.\n\
             Folders work for: route, controller, request, resource, service\n\
             (e.g. `g resource admin/Order ...` reuses the model Order)"
        );
    }
    Ok(())
}

/// Nothing is written unless the file is new and every folder can be a
/// Rust module (no `admin.rs` file next to a new `admin/` folder).
fn check_free(root: &Path, base: &str, p: &ModPath, what: &str) -> Result<()> {
    for depth in 0..p.folders.len() {
        let flat = p.dir(base, depth).join(format!("{}.rs", p.folders[depth]));
        if root.join(&flat).exists() {
            bail!(
                "{} is a file, so `{}` cannot also be a folder",
                flat.display(),
                p.folders[depth]
            );
        }
    }
    let file = p.file(base);
    if root.join(&file).exists() {
        bail!("{what} {} already exists", file.display());
    }
    let as_dir = p.dir(base, p.folders.len()).join(&p.leaf);
    if root.join(&as_dir).is_dir() {
        bail!(
            "{} is a folder, so `{}` cannot also be a {what} file",
            as_dir.display(),
            p.leaf
        );
    }
    Ok(())
}

/// `pub mod admin;` in `src/<base>/mod.rs`, `pub mod orders;` in
/// `src/<base>/admin/mod.rs`, creating folder `mod.rs` files as needed.
fn declare_mods(root: &Path, base: &str, p: &ModPath) -> Result<()> {
    for depth in 0..p.folders.len() {
        let child_mod = root.join(p.dir(base, depth + 1)).join("mod.rs");
        if !child_mod.exists() {
            write_file(
                root,
                &p.dir(base, depth + 1).join("mod.rs"),
                &format!("//! `{}` folder.\n", p.url_prefix(depth + 1)),
            )?;
        }
        append_mod(
            &root.join(p.dir(base, depth)).join("mod.rs"),
            &p.folders[depth],
        )?;
    }
    append_mod(
        &root.join(p.dir(base, p.folders.len())).join("mod.rs"),
        &p.leaf,
    )
}

impl ModPath {
    /// `admin/shop` for depth 2.
    fn url_prefix(&self, depth: usize) -> String {
        self.folders[..depth].join("/")
    }
}

const GROUP_MARKER: &str = "// fornthulani:group-register";

/// Fails before anything is written if an existing folder `mod.rs` in
/// src/routes was edited so the generator cannot add to its group.
fn check_route_groups(root: &Path, p: &ModPath) -> Result<()> {
    for depth in 1..=p.folders.len() {
        let mod_rs = root.join(p.dir("routes", depth)).join("mod.rs");
        let Ok(s) = fs::read_to_string(&mod_rs) else {
            continue;
        };
        let child = p.folders.get(depth).unwrap_or(&p.leaf);
        if !s.contains(&format!("{child}::register(router);")) && !s.contains(GROUP_MARKER) {
            bail!(
                "{} has no `{GROUP_MARKER}` line: add it inside `router.group(..)`, \
                 or add `{child}::register(router);` there yourself",
                mod_rs.display()
            );
        }
    }
    Ok(())
}

/// Declares the route module and calls its `register` from the right place:
/// `src/routes/mod.rs` for flat names, the folder's `router.group(..)` otherwise.
fn register_route(root: &Path, p: &ModPath) -> Result<()> {
    for depth in 0..p.folders.len() {
        let group_dir = p.dir("routes", depth + 1);
        if !root.join(&group_dir).join("mod.rs").exists() {
            write_file(
                root,
                &group_dir.join("mod.rs"),
                &route::group(
                    &format!("/{}", p.folders[depth]),
                    &format!("/{}", p.url_prefix(depth + 1)),
                ),
            )?;
        }
        add_register_at(root, p, depth, &p.folders[depth])?;
    }
    add_register_at(root, p, p.folders.len(), &p.leaf)
}

fn add_register_at(root: &Path, p: &ModPath, depth: usize, module: &str) -> Result<()> {
    let mod_rs = root.join(p.dir("routes", depth)).join("mod.rs");
    append_mod(&mod_rs, module)?;
    if depth == 0 {
        return append_register(&mod_rs, module);
    }
    let mut s = fs::read_to_string(&mod_rs)?;
    if !s.contains(&format!("{module}::register(router);")) {
        insert_before_marker(
            &mut s,
            GROUP_MARKER,
            &format!("        {module}::register(router);\n"),
        )?;
        fs::write(&mod_rs, s)?;
    }
    Ok(())
}

struct Names {
    snake: String,
    pascal: String,
    table: String,
}

fn model_names(name: &str) -> Result<Names> {
    let s = sanitize_ident(name)?;
    Ok(Names {
        pascal: pascal(&s),
        table: plural(&s),
        snake: s,
    })
}

fn require_orm(root: &Path) -> Result<()> {
    let cargo = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    if !cargo.contains("fornthulani-plugin-orm") {
        bail!(
            "this project does not use the ORM plugin (create it with `fornthulani new <name> --db sqlite|postgres|mysql`)"
        );
    }
    Ok(())
}

fn fields_or_bail(specs: &[String]) -> Result<Vec<Field>> {
    parse_fields(specs).map_err(|e| anyhow!(e))
}

/// A migration timestamp later than every existing one, so migrations
/// generated in the same second still run in the order they were created
/// (`g resource Author` then `g resource Book author_id:foreign`).
fn next_migration_stamp(root: &Path) -> String {
    let now = timestamp_now();
    let latest = fs::read_dir(root.join("src/migrations"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let digits: String = name.strip_prefix('m')?.chars().take(14).collect();
            (digits.len() == 14 && digits.chars().all(|c| c.is_ascii_digit()))
                .then(|| digits.parse::<u64>().ok())
                .flatten()
        })
        .max();
    match (now.parse::<u64>(), latest) {
        (Ok(n), Some(l)) if n <= l => format!("{:014}", l + 1),
        _ => now,
    }
}

fn create_migration(root: &Path, slug: &str, body: &str) -> Result<String> {
    let full = format!("{}_{slug}", next_migration_stamp(root));
    let module = format!("m{full}");
    let rel = PathBuf::from("src/migrations").join(format!("{module}.rs"));
    if root.join(&rel).exists() {
        bail!("migration `{module}` already exists");
    }
    write_file(root, &rel, body)?;
    let mod_rs = root.join("src/migrations/mod.rs");
    let mut s =
        fs::read_to_string(&mod_rs).with_context(|| format!("reading {}", mod_rs.display()))?;
    insert_before_marker(
        &mut s,
        "// fornthulani:migration-mods",
        &format!("pub mod {module};\n"),
    )?;
    insert_before_marker(
        &mut s,
        "// fornthulani:migration-list",
        &format!("        Migration::new(\"{full}\", {module}::up, {module}::down),\n"),
    )?;
    fs::write(&mod_rs, s)?;
    Ok(full)
}

fn generate_model(name: &str, specs: &[String]) -> Result<()> {
    no_folder(name, "model")?;
    let root = project_root()?;
    require_orm(&root)?;
    let n = model_names(name)?;
    let fields = fields_or_bail(specs)?;
    let rel = PathBuf::from("src/models").join(format!("{}.rs", n.snake));
    if root.join(&rel).exists() {
        bail!("model `{}` already exists", n.snake);
    }
    write_file(
        &root,
        &rel,
        &orm::model(&n.pascal, &n.table, &fields, false),
    )?;
    append_mod(&root.join("src/models/mod.rs"), &n.snake)?;
    let migration = create_migration(
        &root,
        &format!("create_{}_table", n.table),
        &orm::migration(&n.table, &fields, false),
    )?;
    println!("added model {} (table `{}`)", n.pascal, n.table);
    println!("added migration {migration}");
    println!("  cargo run -- migrate");
    Ok(())
}

fn generate_migration(name: &str) -> Result<()> {
    no_folder(name, "migration")?;
    let root = project_root()?;
    require_orm(&root)?;
    let slug = sanitize_ident(name)?;
    let full = create_migration(&root, &slug, &orm::blank_migration())?;
    println!("added migration {full}");
    Ok(())
}

fn generate_request(name: &str, specs: &[String]) -> Result<()> {
    let root = project_root()?;
    require_orm(&root)?;
    let p = ModPath::parse(name)?;
    let n = model_names(&p.leaf)?;
    let fields = fields_or_bail(specs)?;
    check_free(&root, "requests", &p, "request")?;
    write_file(
        &root,
        &p.file("requests"),
        &orm::request(&n.pascal, &p.url(&n.table), &fields),
    )?;
    declare_mods(&root, "requests", &p)?;
    println!(
        "added requests Store{0} / Update{0} (crate::requests::{1})",
        n.pascal,
        p.module()
    );
    Ok(())
}

/// `g resource Order ...` creates everything. `g resource admin/Order ...`
/// puts the requests, controller and routes in `admin/` (URL `/admin/orders`,
/// route names `admin.orders.*`) and shares the model, table and policy:
/// they are created the first time and reused after that.
fn generate_resource(name: &str, specs: &[String], owned_flag: bool) -> Result<()> {
    let root = project_root()?;
    require_orm(&root)?;
    require_file(&root, "src/policies/mod.rs", "policies")?;
    let p = ModPath::parse(name)?;
    let n = model_names(&p.leaf)?;
    let fields = fields_or_bail(specs)?;
    if fields.is_empty() {
        bail!("give at least one field, e.g. `title:string`");
    }
    if fields.iter().any(|f| f.name == "user_id") && owned_flag {
        bail!("`--owned` adds `user_id` itself: remove it from the fields");
    }
    let owned = owned_flag;
    let model_rel = PathBuf::from("src/models").join(format!("{}.rs", n.snake));
    let policy_rel = PathBuf::from("src/policies").join(format!("{}_policy.rs", n.snake));

    // Flat names keep the old rule: the model must be new. In a folder an
    // existing model is reused (same table, same policy).
    let reuse = !p.is_flat() && root.join(&model_rel).exists();
    let mut owned = owned;
    if reuse {
        // The model decides: an owned model (`user_id`) gets an owned
        // controller in every folder, so inserts always set the owner.
        let model = fs::read_to_string(root.join(&model_rel))?;
        owned = model.contains("pub user_id: i64");
        if fields.iter().any(|f| f.name == "user_id") && owned {
            bail!(
                "model {} is owned: remove `user_id` from the fields",
                n.pascal
            );
        }
    } else {
        for rel in [&model_rel, &policy_rel] {
            if root.join(rel).exists() {
                bail!("{} already exists", rel.display());
            }
        }
    }
    check_free(&root, "requests", &p, "request")?;
    check_free(&root, "controllers", &p, "controller")?;
    check_free(&root, "routes", &p, "route")?;
    check_route_groups(&root, &p)?;

    let url = p.url(&n.table);
    let req_mod = p.module_of(&n.snake);
    write_file(
        &root,
        &p.file("requests"),
        &orm::request(&n.pascal, &url, &fields),
    )?;
    write_file(
        &root,
        &p.file("controllers"),
        &orm::controller(
            &n.snake, &n.pascal, &n.table, &fields, owned, &req_mod, &url,
        ),
    )?;
    write_file(
        &root,
        &p.file("routes"),
        &orm::routes(&p.module(), &n.snake, &n.table, &p.dotted_of(&n.table)),
    )?;
    declare_mods(&root, "requests", &p)?;
    declare_mods(&root, "controllers", &p)?;
    register_route(&root, &p)?;

    if reuse {
        println!("added resource {} -> /{url}", n.pascal);
        println!(
            "  reuses model {} (table `{}`) and src/policies/{}_policy.rs{}",
            n.pascal,
            n.table,
            n.snake,
            if owned { " (owned)" } else { "" }
        );
        if owned_flag && !owned {
            println!("  note: --owned ignored, model {} has no user_id", n.pascal);
        }
        println!("  cargo run");
        return Ok(());
    }

    write_file(
        &root,
        &model_rel,
        &orm::model(&n.pascal, &n.table, &fields, owned),
    )?;
    append_mod(&root.join("src/models/mod.rs"), &n.snake)?;
    let migration = create_migration(
        &root,
        &format!("create_{}_table", n.table),
        &orm::migration(&n.table, &fields, owned),
    )?;
    let mode = if owned {
        PolicyMode::Owned
    } else {
        PolicyMode::Open
    };
    generate_policy(&n.snake, mode, false)?;
    println!("added resource {} -> /{url}", n.pascal);
    println!("  policy src/policies/{}_policy.rs", n.snake);
    println!("  migration {migration}");
    println!("  cargo run -- migrate && cargo run");
    Ok(())
}

/// `Post`, `PostPolicy`, `post_observer` -> `post` (the suffix is optional).
fn strip_suffix_name(name: &str, suffix: &str) -> Result<String> {
    let s = sanitize_ident(name)?;
    let stripped = s.strip_suffix(&format!("_{suffix}")).unwrap_or(&s);
    sanitize_ident(stripped)
}

fn require_file(root: &Path, rel: &str, what: &str) -> Result<()> {
    if !root.join(rel).exists() {
        bail!(
            "`{rel}` is missing: this project was created before {what} were generated. \
             Create a new app with `fornthulani new <name> --db ...` and copy the file over."
        );
    }
    Ok(())
}

fn require_model(root: &Path, n: &Names) -> Result<()> {
    if !root.join(format!("src/models/{}.rs", n.snake)).exists() {
        bail!(
            "model `{}` not found (src/models/{}.rs). Create it first: fornthulani g model {} ...",
            n.pascal,
            n.snake,
            n.pascal
        );
    }
    Ok(())
}

/// Write `src/<dir>/<file>.rs`, add `pub mod` and a registration line
/// before the `// fornthulani:<marker>-...` comments in `src/<dir>/mod.rs`.
fn add_registered(
    root: &Path,
    dir: &str,
    module: &str,
    marker: &str,
    body: &str,
    register: &str,
) -> Result<()> {
    let rel = PathBuf::from("src").join(dir).join(format!("{module}.rs"));
    if root.join(&rel).exists() {
        bail!("{} already exists", rel.display());
    }
    let mod_rs = root.join("src").join(dir).join("mod.rs");
    let mut s =
        fs::read_to_string(&mod_rs).with_context(|| format!("reading {}", mod_rs.display()))?;
    insert_before_marker(
        &mut s,
        &format!("// fornthulani:{marker}-mods"),
        &format!("pub mod {module};\n"),
    )?;
    insert_before_marker(
        &mut s,
        &format!("// fornthulani:{marker}-register"),
        &format!("    {register};\n"),
    )?;
    write_file(root, &rel, body)?;
    fs::write(&mod_rs, s)?;
    Ok(())
}

fn generate_job(name: &str) -> Result<()> {
    no_folder(name, "job")?;
    let root = project_root()?;
    require_orm(&root)?;
    require_file(&root, "src/jobs/mod.rs", "jobs")?;
    let snake = strip_suffix_name(name, "job")?;
    let pascal = pascal(&snake);
    add_registered(
        &root,
        "jobs",
        &snake,
        "job",
        &extras::job(&pascal, &snake),
        &format!("jobs::register::<{snake}::{pascal}>()"),
    )?;
    println!("added job {pascal} (src/jobs/{snake}.rs)");
    println!("  dispatch: {pascal} {{}}.dispatch()?   (use fornthulani_plugin_jobs::Job;)");
    println!("  worker:   cargo run -- queue:work");
    Ok(())
}

fn generate_policy(name: &str, mode: PolicyMode, standalone: bool) -> Result<()> {
    no_folder(name, "policy")?;
    let root = project_root()?;
    require_orm(&root)?;
    require_file(&root, "src/policies/mod.rs", "policies")?;
    let n = model_names(&strip_suffix_name(name, "policy")?)?;
    if standalone {
        require_model(&root, &n)?;
    }
    let module = format!("{}_policy", n.snake);
    add_registered(
        &root,
        "policies",
        &module,
        "policy",
        &extras::policy(&n.pascal, &n.snake, mode),
        &format!("Gate::policy({module}::{}Policy)", n.pascal),
    )?;
    if standalone {
        println!("added policy {}Policy (src/policies/{module}.rs)", n.pascal);
        println!("  use: policies::authorize(req, Ability::Update, &item)?;");
    }
    Ok(())
}

fn generate_observer(name: &str) -> Result<()> {
    no_folder(name, "observer")?;
    let root = project_root()?;
    require_orm(&root)?;
    require_file(&root, "src/observers/mod.rs", "observers")?;
    let n = model_names(&strip_suffix_name(name, "observer")?)?;
    require_model(&root, &n)?;
    let module = format!("{}_observer", n.snake);
    add_registered(
        &root,
        "observers",
        &module,
        "observer",
        &extras::observer(&n.pascal, &n.snake),
        &format!(
            "crate::models::{}::{}::observe({module}::{}Observer)",
            n.snake, n.pascal, n.pascal
        ),
    )?;
    println!(
        "added observer {}Observer (src/observers/{module}.rs)",
        n.pascal
    );
    Ok(())
}

fn project_root() -> Result<PathBuf> {
    let mut dir = std::env::current_dir()?;
    loop {
        if dir.join("Cargo.toml").exists() && dir.join("src/main.rs").exists() {
            return Ok(dir);
        }
        if !dir.pop() {
            bail!("not inside a fornthulani project (no Cargo.toml + src/main.rs found)");
        }
    }
}

fn write_file(root: &Path, rel: &Path, content: &str) -> Result<()> {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    fs::write(&path, content).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

fn append_mod(mod_rs: &Path, mod_name: &str) -> Result<()> {
    let mut s = fs::read_to_string(mod_rs).unwrap_or_default();
    let line = format!("pub mod {mod_name};\n");
    if !s.contains(&line) {
        // Keep `pub mod` lines together at the top: insert after the last
        // one at the start of a line, or at the very top if there is none.
        let mut at = None;
        let mut pos = 0;
        for l in s.split_inclusive('\n') {
            pos += l.len();
            if l.starts_with("pub mod ") || l.starts_with("mod ") {
                at = Some(pos);
            }
        }
        match at {
            Some(i) if s[..i].ends_with('\n') => s.insert_str(i, &line),
            Some(i) => s.insert_str(i, &format!("\n{line}")),
            None if s.is_empty() => s.push_str(&line),
            None => {
                // After any leading inner docs / attributes (`//!`, `#![..]`).
                let mut i = 0;
                for l in s.split_inclusive('\n') {
                    if l.starts_with("//!") || l.starts_with("#!") {
                        i += l.len();
                    } else {
                        break;
                    }
                }
                s.insert_str(i, &line);
            }
        }
        fs::write(mod_rs, s)?;
    }
    Ok(())
}

fn append_register(mod_rs: &Path, mod_name: &str) -> Result<()> {
    let mut s = fs::read_to_string(mod_rs)?;
    let marker = "    hello::register(router);\n";
    let line = format!("    {mod_name}::register(router);\n");
    if !s.contains(&line) {
        if let Some(idx) = s.find(marker) {
            let insert = idx + marker.len();
            s.insert_str(insert, &line);
        } else if let Some(idx) = s.rfind('}') {
            s.insert_str(idx, &line);
        } else {
            s.push_str(&line);
        }
        fs::write(mod_rs, s)?;
    }
    Ok(())
}

fn insert_before_marker(s: &mut String, marker: &str, text: &str) -> Result<()> {
    let idx = s
        .find(marker)
        .ok_or_else(|| anyhow!("marker `{marker}` not found"))?;
    let line_start = s[..idx].rfind('\n').map(|i| i + 1).unwrap_or(0);
    s.insert_str(line_start, text);
    Ok(())
}

/// `.env` holds secrets: owner read/write only (Unix).
fn restrict_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn init_git(root: &Path) -> Result<()> {
    let _ = std::process::Command::new("git")
        .arg("init")
        .arg("--quiet")
        .current_dir(root)
        .status();
    Ok(())
}

fn is_valid_crate_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
}

fn sanitize_ident(s: &str) -> Result<String> {
    let id = snake(s);
    let valid = id.chars().next().is_some_and(|c| c.is_ascii_lowercase());
    if !valid {
        bail!("`{s}` does not make a valid name");
    }
    if matches!(
        id.as_str(),
        "mod" | "self" | "super" | "crate" | "type" | "match" | "use" | "fn" | "gen" | "async"
    ) {
        bail!("`{id}` is a Rust keyword");
    }
    Ok(id)
}
