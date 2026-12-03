//! `[jobs]` configuration, with `JOBS_*` environment overrides.

use serde::Deserialize;
use std::str::FromStr;
use std::sync::RwLock;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct JobsConfig {
    /// Queue used by jobs that do not name one. (`JOBS_DEFAULT_QUEUE`)
    pub default_queue: String,
    /// Sleep between polls when no job is ready. (`JOBS_POLL_INTERVAL_MS`)
    pub poll_interval_ms: u64,
    /// Jobs processed by `queue:work --once`. (`JOBS_BATCH_SIZE`)
    pub batch_size: u32,
    /// Parallel worker threads. (`JOBS_MAX_CONCURRENCY`)
    pub max_concurrency: u32,
    /// Timeout for jobs that do not set one. (`JOBS_DEFAULT_TIMEOUT_SECS`)
    pub default_timeout_secs: u64,
    /// Attempts for jobs that do not set it. (`JOBS_DEFAULT_MAX_ATTEMPTS`)
    pub default_max_attempts: u32,
    /// `queue:flush` removes succeeded jobs older than this.
    /// (`JOBS_PURGE_SUCCEEDED_AFTER_SECS`)
    pub purge_succeeded_after_secs: u64,
    /// `queue:flush` removes failed jobs older than this.
    /// (`JOBS_PURGE_FAILED_AFTER_SECS`)
    pub purge_failed_after_secs: u64,
    /// Jobs slower than this are logged. (`JOBS_SLOW_JOB_THRESHOLD_MS`)
    pub slow_job_threshold_ms: u64,
    /// Master switch for `schedule:run`. (`JOBS_SCHEDULE_ENABLED`)
    pub schedule_enabled: bool,
    /// Scheduled tasks to skip, by name. (`JOBS_SCHEDULE_DISABLED=a,b`)
    pub schedule_disabled: Vec<String>,
}

impl Default for JobsConfig {
    fn default() -> Self {
        Self {
            default_queue: "default".into(),
            poll_interval_ms: 100,
            batch_size: 10,
            max_concurrency: 4,
            default_timeout_secs: 60,
            default_max_attempts: 3,
            purge_succeeded_after_secs: 24 * 3600,
            purge_failed_after_secs: 7 * 24 * 3600,
            slow_job_threshold_ms: 5_000,
            schedule_enabled: true,
            schedule_disabled: Vec::new(),
        }
    }
}

fn env_parse<T: FromStr>(name: &str, target: &mut T) {
    if let Ok(raw) = std::env::var(name) {
        match raw.trim().parse::<T>() {
            Ok(v) => *target = v,
            Err(_) => eprintln!("[jobs] ignoring invalid {name}={raw:?}"),
        }
    }
}

impl JobsConfig {
    /// Apply `JOBS_*` environment variables on top of the current values.
    pub fn apply_env(&mut self) {
        let queue = std::env::var("JOBS_DEFAULT_QUEUE")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        if let Some(q) = queue {
            self.default_queue = q;
        }
        env_parse("JOBS_POLL_INTERVAL_MS", &mut self.poll_interval_ms);
        env_parse("JOBS_BATCH_SIZE", &mut self.batch_size);
        env_parse("JOBS_MAX_CONCURRENCY", &mut self.max_concurrency);
        env_parse("JOBS_DEFAULT_TIMEOUT_SECS", &mut self.default_timeout_secs);
        env_parse("JOBS_DEFAULT_MAX_ATTEMPTS", &mut self.default_max_attempts);
        env_parse(
            "JOBS_PURGE_SUCCEEDED_AFTER_SECS",
            &mut self.purge_succeeded_after_secs,
        );
        env_parse(
            "JOBS_PURGE_FAILED_AFTER_SECS",
            &mut self.purge_failed_after_secs,
        );
        env_parse(
            "JOBS_SLOW_JOB_THRESHOLD_MS",
            &mut self.slow_job_threshold_ms,
        );
        if let Ok(v) = std::env::var("JOBS_SCHEDULE_ENABLED") {
            match v.trim().to_ascii_lowercase().as_str() {
                "1" | "true" | "yes" | "on" => self.schedule_enabled = true,
                "0" | "false" | "no" | "off" => self.schedule_enabled = false,
                _ => eprintln!("[jobs] ignoring invalid JOBS_SCHEDULE_ENABLED={v:?}"),
            }
        }
        if let Ok(v) = std::env::var("JOBS_SCHEDULE_DISABLED") {
            self.schedule_disabled = v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        // values that would make the worker spin or do nothing
        self.max_concurrency = self.max_concurrency.max(1);
        self.batch_size = self.batch_size.max(1);
        self.default_max_attempts = self.default_max_attempts.max(1);
        self.default_timeout_secs = self.default_timeout_secs.max(1);
    }
}

static CONFIG: RwLock<Option<JobsConfig>> = RwLock::new(None);

/// Install the configuration (usually the `[jobs]` section of
/// `fornthulani.toml`). Environment variables are applied on top.
pub fn configure(mut cfg: JobsConfig) {
    cfg.apply_env();
    *CONFIG.write().unwrap_or_else(|e| e.into_inner()) = Some(cfg);
}

/// The active configuration (defaults + environment if never configured).
pub fn config() -> JobsConfig {
    if let Some(c) = CONFIG.read().unwrap_or_else(|e| e.into_inner()).clone() {
        return c;
    }
    let mut c = JobsConfig::default();
    c.apply_env();
    c
}
