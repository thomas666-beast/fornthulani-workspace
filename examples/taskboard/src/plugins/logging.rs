use fornthulani::Server;

pub fn init_from_server(server: &Server) {
    match server.app_config::<crate::config::Config>() {
        Some(c) => init_from_config(c),
        None => eprintln!("[logging] no app config on server"),
    }
}

/// Logging without a server (e.g. the queue worker).
pub fn init_from_config(cfg: &crate::config::Config) {
    if let Err(e) =
        fornthulani_plugin_log::init_both(cfg.logging.app_log.as_str(), cfg.logging.to_stdout)
    {
        eprintln!("[logging] cannot open `{}`: {e}", cfg.logging.app_log);
        return;
    }

    for ch in &cfg.logging.channels {
        match fornthulani_plugin_log::add_channel(ch.name.clone(), ch.path.as_str()) {
            Ok(b) => {
                b.mirror_to_app(ch.mirror_to_app);
            }
            Err(e) => {
                eprintln!("[logging] cannot open channel `{}`: {e}", ch.name);
            }
        }
    }
}

pub fn middleware() -> fornthulani_plugin_log::Log {
    fornthulani_plugin_log::Log::new()
}
