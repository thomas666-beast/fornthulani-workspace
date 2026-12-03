//! Server configuration: resource limits, timeouts and production mode.
//!
//! The defaults are deliberately conservative. A server built with
//! `Server::new(router)` already enforces them; you only touch this
//! module to loosen or tighten a specific limit.

use std::time::Duration;

/// Limits and behaviour switches for a [`crate::Server`].
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Max bytes of the request line (`GET /path HTTP/1.1\r\n`). Longer -> 414.
    pub max_request_line: usize,
    /// Max total bytes of the header section. Larger -> 431.
    pub max_header_bytes: usize,
    /// Max number of header fields. More -> 431.
    pub max_headers: usize,
    /// Max request body in bytes. Larger -> 413 (checked *before* reading).
    pub max_body_bytes: usize,
    /// Total time allowed to receive the request line + headers. Stops slowloris.
    pub header_timeout: Duration,
    /// Total time allowed to receive the body.
    pub body_timeout: Duration,
    /// Time allowed for any single write to the client.
    pub write_timeout: Duration,
    /// Max simultaneous connections. Extra connections get a fast 503.
    pub max_connections: usize,
    /// API-only production mode: every error is JSON (`{"message": ...}`),
    /// and API-appropriate security headers (`Cache-Control: no-store`,
    /// a locked-down CSP) are added.
    pub api_only: bool,
    /// Add baseline security headers (`X-Content-Type-Options: nosniff`, ...)
    /// to every response. Headers a handler sets itself are never overwritten.
    pub security_headers: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            max_request_line: 8 * 1024,
            max_header_bytes: 16 * 1024,
            max_headers: 64,
            max_body_bytes: 1024 * 1024,
            header_timeout: Duration::from_secs(10),
            body_timeout: Duration::from_secs(30),
            write_timeout: Duration::from_secs(30),
            max_connections: 1024,
            api_only: false,
            security_headers: true,
        }
    }
}

impl ServerConfig {
    /// Secure defaults for a development server (plain-text errors).
    pub fn development() -> Self {
        Self::default()
    }

    /// Preset for a production JSON API: [`ServerConfig::api_only`] on.
    ///
    /// fornthulani speaks plain HTTP. In production run it behind a
    /// TLS-terminating reverse proxy (nginx, Caddy, a cloud load balancer)
    /// and bind to a private interface.
    pub fn production() -> Self {
        Self {
            api_only: true,
            ..Self::default()
        }
    }

    pub fn max_body_bytes(mut self, n: usize) -> Self {
        self.max_body_bytes = n;
        self
    }

    pub fn max_connections(mut self, n: usize) -> Self {
        self.max_connections = n.max(1);
        self
    }

    pub fn header_timeout(mut self, d: Duration) -> Self {
        self.header_timeout = d;
        self
    }

    pub fn body_timeout(mut self, d: Duration) -> Self {
        self.body_timeout = d;
        self
    }

    pub fn write_timeout(mut self, d: Duration) -> Self {
        self.write_timeout = d;
        self
    }

    pub fn api_only(mut self, yes: bool) -> Self {
        self.api_only = yes;
        self
    }

    pub fn security_headers(mut self, yes: bool) -> Self {
        self.security_headers = yes;
        self
    }
}
