use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub server: ServerSection,
    pub logging: LoggingConfig,
    pub cors: CorsConfig,
    pub database: DatabaseConfig,
    pub auth: AuthConfig,
    pub jobs: fornthulani_plugin_jobs::JobsConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ServerSection {
    pub host: String,
    pub port: u16,
    pub production: bool,
    pub max_body_bytes: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LoggingConfig {
    pub app_log: String,
    pub to_stdout: bool,
    pub channels: Vec<LoggingChannel>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoggingChannel {
    pub name: String,
    pub path: String,
    #[serde(default = "default_mirror")]
    pub mirror_to_app: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DatabaseConfig {
    pub driver: String,
    pub url: String,
    pub max_connections: usize,
    pub statement_timeout_ms: u64,
}

#[derive(Clone, Deserialize)]
#[serde(default)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub csrf_secret: String,
    pub api_key: String,
    pub issuer: String,
    pub audience: String,
    pub token_ttl_secs: u64,
    pub rate_per_minute: u32,
    pub login_rate_per_minute: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CorsConfig {
    pub allowed_origins: Vec<String>,
}

fn default_mirror() -> bool { true }

/// Secrets are never printed, even by `{:?}`.
impl std::fmt::Debug for AuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthConfig")
            .field("jwt_secret", &"<redacted>")
            .field("csrf_secret", &"<redacted>")
            .field("api_key", &"<redacted>")
            .field("issuer", &self.issuer)
            .field("audience", &self.audience)
            .field("token_ttl_secs", &self.token_ttl_secs)
            .finish()
    }
}

impl Default for ServerSection {
    fn default() -> Self {
        Self { host: "127.0.0.1".into(), port: 8080, production: false, max_body_bytes: 1024 * 1024 }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self { app_log: "storage/logs/app.log".into(), to_stdout: true, channels: Vec::new() }
    }
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            driver: "sqlite".into(),
            url: "app.db".into(),
            max_connections: 10,
            statement_timeout_ms: 5_000,
        }
    }
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            jwt_secret: String::new(),
            csrf_secret: String::new(),
            api_key: String::new(),
            issuer: "app".into(),
            audience: "app-api".into(),
            token_ttl_secs: 900,
            rate_per_minute: 300,
            login_rate_per_minute: 5,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let mut cfg = match std::fs::read_to_string("fornthulani.toml") {
            Ok(raw) => toml::from_str(&raw).map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e.to_string()),
        };
        cfg.apply_env();
        cfg.check()?;
        Ok(cfg)
    }

    /// Refuse to start with unsafe settings.
    fn check(&self) -> Result<(), String> {
        if self.auth.jwt_secret.len() < 32 {
            return Err("JWT_SECRET must be at least 32 bytes (see .env)".into());
        }
        if self.server.production && self.database.url.contains(":secret@") {
            return Err("DATABASE_URL still has the example password".into());
        }
        Ok(())
    }

    fn apply_env(&mut self) {
        if let Some(v) = env("APP_ENV") {
            self.server.production = matches!(v.to_ascii_lowercase().as_str(), "production" | "prod");
        }
        if let Some(v) = env("HOST") { self.server.host = v; }
        if let Some(p) = env("PORT").and_then(|p| p.parse().ok()) {
            self.server.port = p;
        }
        if let Some(v) = env("LOGGING_APP_LOG") { self.logging.app_log = v; }
        if let Some(v) = env("CORS_ALLOWED_ORIGINS") {
            self.cors.allowed_origins =
                v.split(',').map(str::trim).filter(|o| !o.is_empty()).map(String::from).collect();
        }
        if let Some(v) = env("DATABASE_DRIVER") { self.database.driver = v; }
        if let Some(v) = env("DATABASE_URL") { self.database.url = v; }
        if let Some(v) = env("JWT_SECRET") { self.auth.jwt_secret = v; }
        if let Some(v) = env("CSRF_SECRET") { self.auth.csrf_secret = v; }
        if let Some(v) = env("API_KEY") { self.auth.api_key = v; }
    }
}

pub fn get() -> &'static Config {
    static CONFIG: OnceLock<Config> = OnceLock::new();
    CONFIG.get_or_init(|| match Config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("fatal: cannot load configuration: {e}");
            std::process::exit(1);
        }
    })
}

fn env(key: &str) -> Option<String> {
    if let Ok(v) = std::env::var(key) {
        return Some(v);
    }
    static DOTENV: OnceLock<Vec<(String, String)>> = OnceLock::new();
    DOTENV
        .get_or_init(|| {
            let raw = std::fs::read_to_string(".env").unwrap_or_default();
            raw.lines()
                .filter_map(|line| {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') {
                        return None;
                    }
                    let line = line.strip_prefix("export ").unwrap_or(line);
                    let (k, v) = line.split_once('=')?;
                    let v = v.trim();
                    let v = v
                        .strip_prefix('"')
                        .and_then(|x| x.strip_suffix('"'))
                        .or_else(|| v.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')))
                        .unwrap_or(v);
                    Some((k.trim().to_string(), v.to_string()))
                })
                .collect()
        })
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .filter(|v| !v.is_empty())
}
