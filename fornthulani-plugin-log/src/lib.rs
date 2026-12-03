//! Laravel-style logging for fornthulani.
//!
//! One default log (like `laravel.log`), plus named channels (like
//! `Log::channel('auth')`).

mod backend;
mod channel;
mod format;
mod macros;
mod record;

pub use backend::{Format, LogBackend};
pub use channel::Channel;
pub use record::{Level, LogRecord};

use std::collections::HashMap;
use std::io;
use std::sync::{OnceLock, RwLock};

// ---------------------------------------------------------------------
// internal registry
// ---------------------------------------------------------------------

pub(crate) struct SinkConfig {
    pub(crate) backend: Box<dyn backend::LogBackend>,
    pub(crate) mirror_to_app: bool,
}

pub(crate) struct Registry {
    /// `""` is app.log. Other keys are channel names.
    pub(crate) sinks: HashMap<String, SinkConfig>,
    /// The default channel (always `""`).
    pub(crate) default_channel: String,
}

static REGISTRY: OnceLock<RwLock<Registry>> = OnceLock::new();

pub(crate) const DEFAULT_CHANNEL: &str = "";

// ---------------------------------------------------------------------
// setup
// ---------------------------------------------------------------------

pub fn init(path: impl Into<String>) -> io::Result<()> {
    init_with(path.into(), backend::Format::Text, false)
}

pub fn init_both(path: impl Into<String>, to_stdout: bool) -> io::Result<()> {
    init_with(path.into(), backend::Format::Text, to_stdout)
}

pub fn init_json(path: impl Into<String>) -> io::Result<()> {
    init_with(path.into(), backend::Format::Json, false)
}

fn init_with(path: String, format: backend::Format, to_stdout: bool) -> io::Result<()> {
    if REGISTRY.get().is_some() {
        return Ok(());
    }

    let backend: Box<dyn backend::LogBackend> = if to_stdout {
        Box::new(backend::file::FileAndStdout::open_with_format(
            &path, format,
        )?)
    } else {
        Box::new(backend::file::File::open_with_format(&path, format)?)
    };

    let mut sinks = HashMap::new();
    sinks.insert(
        DEFAULT_CHANNEL.to_string(),
        SinkConfig {
            backend,
            mirror_to_app: false,
        },
    );

    let _ = REGISTRY.set(RwLock::new(Registry {
        sinks,
        default_channel: DEFAULT_CHANNEL.to_string(),
    }));
    Ok(())
}

/// Register a named channel. `channel!("auth").info(...)` then writes to
/// `auth.log` **and** mirrors to `app.log` with an `[auth]` prefix.
pub fn add_channel(name: impl Into<String>, path: impl Into<String>) -> io::Result<ChannelBuilder> {
    let name: String = name.into();
    let path: String = path.into();

    let reg = REGISTRY.get().ok_or_else(|| {
        io::Error::other("call fornthulani_plugin_log::init(...) before add_channel(...)")
    })?;
    let file = backend::file::File::open(&path)?;
    let mut g = reg.write().unwrap_or_else(|e| e.into_inner());
    g.sinks.insert(
        name.clone(),
        SinkConfig {
            backend: Box::new(file),
            mirror_to_app: true,
        },
    );
    Ok(ChannelBuilder {
        registry: reg,
        name,
    })
}

pub struct ChannelBuilder {
    registry: &'static RwLock<Registry>,
    name: String,
}

impl ChannelBuilder {
    /// Choose whether this channel's lines are also written to app.log.
    /// Default: `true`.
    pub fn mirror_to_app(self, yes: bool) -> Self {
        if let Ok(mut g) = self.registry.write()
            && let Some(cfg) = g.sinks.get_mut(&self.name)
        {
            cfg.mirror_to_app = yes;
        }
        self
    }
}

// ---------------------------------------------------------------------
// runtime
// ---------------------------------------------------------------------

/// Internal: called by the macros. Not part of the public API.
#[doc(hidden)]
pub fn log_line(level: Level, channel: &str, message: String) {
    let reg = match REGISTRY.get() {
        Some(r) => r,
        None => return,
    };

    let g = reg.read().unwrap_or_else(|e| e.into_inner());

    // Resolve the channel name: if the caller named a channel that was
    // never registered, fall back to app.log and warn once.
    let effective: String = if g.sinks.contains_key(channel) {
        channel.to_string()
    } else {
        warn_unknown_channel_once(channel);
        g.default_channel.clone()
    };

    let timestamp = crate::record::now_iso();

    // To the channel's own file: no [prefix] needed, the file is the prefix.
    if let Some(cfg) = g.sinks.get(&effective) {
        let own = LogRecord {
            timestamp: timestamp.clone(),
            level,
            channel: String::new(),
            message: message.clone(),
        };
        cfg.backend.write(&own);
    }

    // To app.log: prefix with [channel] so the line is attributable.
    if effective != g.default_channel
        && let Some(cfg) = g.sinks.get(&effective)
        && cfg.mirror_to_app
        && let Some(default_cfg) = g.sinks.get(&g.default_channel)
    {
        let mirrored = LogRecord {
            timestamp,
            level,
            channel: effective.clone(),
            message,
        };
        default_cfg.backend.write(&mirrored);
    }
}

fn warn_unknown_channel_once(channel: &str) {
    use std::collections::HashSet;
    static SEEN: OnceLock<std::sync::Mutex<HashSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| std::sync::Mutex::new(HashSet::new()));
    if let Ok(mut set) = seen.lock()
        && set.insert(channel.to_string())
    {
        eprintln!(
            "[fornthulani-plugin-log] channel `{channel}` is not registered; \
                 falling back to app.log. Call add_channel(\"{channel}\", ...) first."
        );
    }
}

// ---------------------------------------------------------------------
// HTTP middleware
// ---------------------------------------------------------------------

pub struct Log {
    channel: String,
}

impl Log {
    pub fn new() -> Self {
        Self {
            channel: DEFAULT_CHANNEL.to_string(),
        }
    }

    pub fn channel(mut self, name: impl Into<String>) -> Self {
        self.channel = name.into();
        self
    }
}

impl Default for Log {
    fn default() -> Self {
        Self::new()
    }
}

impl fornthulani::Middleware for Log {
    fn before(
        &self,
        req: &mut fornthulani::Request,
    ) -> Result<Option<fornthulani::Response>, fornthulani::ThulaniError> {
        req.extensions.insert(StartTime(std::time::Instant::now()));
        Ok(None)
    }

    fn after(&self, req: &fornthulani::Request, resp: &mut fornthulani::Response) {
        let duration_ms = req
            .extensions
            .get::<StartTime>()
            .map(|s| s.0.elapsed().as_millis() as u64)
            .unwrap_or(0);
        let ip = req
            .remote_addr
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|| "-".into());
        let msg = format!(
            "{} {} {}ms id={} ip={} -> {}",
            req.method,
            req.path,
            duration_ms,
            req.id,
            ip,
            resp.status.code(),
        );
        log_line(Level::Info, &self.channel, msg);
    }
}

struct StartTime(std::time::Instant);
