//! CORS from `[cors] allowed_origins` (off when the list is empty).

use fornthulani::Server;
use fornthulani_plugin_cors::Cors;

use crate::config::Config;

pub fn apply(server: Server, cfg: &Config) -> Server {
    let origins = &cfg.cors.allowed_origins;
    if origins.is_empty() {
        server
    } else if origins.iter().any(|o| o == "*") {
        server.with_middleware(Cors::permissive())
    } else {
        server.with_middleware(Cors::restricted(origins.iter().cloned()))
    }
}
