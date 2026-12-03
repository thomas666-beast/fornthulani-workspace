use crate::config::ServerConfig;
use crate::middleware::Middleware;
use crate::request::Request;
use crate::response::{Body, Response, set_if_absent};
use crate::router::Router;
use crate::status::Status;
use std::any::Any;
use std::io::Read;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub struct Server {
    pub router: Arc<Router>,
    pub middleware: Vec<Arc<dyn Middleware>>,
    pub config: ServerConfig,
    app_config: Option<Arc<dyn Any + Send + Sync>>,
}

pub struct ServerHandle {
    shutdown: Arc<AtomicBool>,
}

impl ServerHandle {
    /// Stop accepting new connections. The accept thread then waits (up
    /// to 30 s) for requests already in progress before it returns, so
    /// joining its `JoinHandle` gives a graceful stop.
    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
    }
}

/// Everything a connection thread needs, shared read-only.
struct Shared {
    router: Arc<Router>,
    middleware: Vec<Arc<dyn Middleware>>,
    config: ServerConfig,
}

/// Decrements the live-connection counter when a connection thread ends,
/// however it ends (including a panic or a failed thread spawn).
struct ConnGuard(Arc<AtomicUsize>);

impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Server {
    /// A server with secure default limits and plain-text errors.
    pub fn new(router: Router) -> Self {
        Self::with_config(router, ServerConfig::default())
    }

    pub fn with_config(router: Router, config: ServerConfig) -> Self {
        Self {
            router: Arc::new(router),
            middleware: Vec::new(),
            config,
            app_config: None,
        }
    }

    /// Production JSON-API preset: see [`ServerConfig::production`].
    pub fn api(router: Router) -> Self {
        Self::with_config(router, ServerConfig::production())
    }

    /// Replace the configuration.
    pub fn configure(mut self, config: ServerConfig) -> Self {
        self.config = config;
        self
    }

    /// Attach the application's configuration to the server. Every plugin
    /// can then read it via [`Server::app_config`], so `plugins::register`
    /// never needs a growing list of arguments:
    ///
    /// ```ignore
    /// let server = Server::new(router).with_app_config(cfg.clone());
    /// let server = plugins::register(server);   // reads config from server
    /// ```
    ///
    /// The config type is type-erased. Calling `app_config::<Wrong>()`
    /// returns `None` rather than misinterpreting the bytes.
    pub fn with_app_config<C: Any + Send + Sync>(mut self, cfg: C) -> Self {
        self.app_config = Some(Arc::new(cfg));
        self
    }

    /// Read the config attached with [`Server::with_app_config`]. `None` if
    /// no config was attached or if `C` is the wrong type.
    pub fn app_config<C: Any + Send + Sync>(&self) -> Option<&C> {
        self.app_config.as_ref()?.downcast_ref::<C>()
    }

    /// Attach a middleware to run for every request, in registration order.
    pub fn with_middleware<M: Middleware>(mut self, mw: M) -> Self {
        self.middleware.push(Arc::new(mw));
        self
    }

    pub fn run_blocking(self, addr: &str) -> std::io::Result<()> {
        let (_handle, join) = self.spawn(addr)?;
        join.join().expect("accept loop panicked");
        Ok(())
    }

    pub fn spawn(self, addr: &str) -> std::io::Result<(ServerHandle, JoinHandle<()>)> {
        let listener = TcpListener::bind(addr)?;
        listener.set_nonblocking(true)?;
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = Arc::clone(&shutdown);
        let active = Arc::new(AtomicUsize::new(0));
        let shared = Arc::new(Shared {
            router: self.router,
            middleware: self.middleware,
            config: self.config,
        });

        let join = std::thread::Builder::new()
            .name("fornthulani-accept".into())
            .spawn(move || {
                while !shutdown_clone.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            if active.load(Ordering::SeqCst) >= shared.config.max_connections {
                                reject_overloaded(stream);
                                continue;
                            }
                            active.fetch_add(1, Ordering::SeqCst);
                            let guard = ConnGuard(Arc::clone(&active));
                            let shared = Arc::clone(&shared);
                            let spawned = std::thread::Builder::new()
                                .name("fornthulani-conn".into())
                                .spawn(move || {
                                    let _guard = guard;
                                    handle_conn(stream, &shared);
                                });
                            if let Err(e) = spawned {
                                eprintln!("[fornthulani] cannot spawn connection thread: {e}");
                            }
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(ref e)
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::Interrupted
                                    | std::io::ErrorKind::ConnectionAborted
                            ) => {}
                        Err(e) => {
                            // Transient (e.g. out of file descriptors). Back
                            // off and keep serving rather than dying.
                            eprintln!("[fornthulani] accept failed: {e}");
                            std::thread::sleep(Duration::from_millis(50));
                        }
                    }
                }
                // Graceful stop: let in-flight requests finish (bounded).
                let deadline = std::time::Instant::now() + Duration::from_secs(30);
                while active.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(10));
                }
            })?;

        Ok((ServerHandle { shutdown }, join))
    }
}

fn reject_overloaded(mut stream: TcpStream) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
    let resp = Response::text(Status::SERVICE_UNAVAILABLE, "Service Unavailable")
        .header("Retry-After", "1");
    let _ = resp.write_to(&mut stream);
    // Closing with unread request bytes makes the OS send a reset that can
    // erase our reply. Take whatever has already arrived (bounded: one read,
    // 20 ms) so the 503 is actually delivered, without stalling the
    // accept loop under a flood.
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(20)));
    let mut sink = [0u8; 4096];
    let _ = stream.read(&mut sink);
}

fn handle_conn(mut stream: TcpStream, shared: &Shared) {
    let cfg = &shared.config;
    // Accepted sockets can inherit non-blocking mode on some platforms.
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(cfg.write_timeout));

    let mut req = match Request::from_stream(&stream, cfg) {
        Ok(r) => r,
        Err(e) => {
            if let Some(resp) = e.into_response() {
                let mut body = Body::Buffered(resp);
                finalize(&mut body, &fresh_id(), cfg);
                let _ = body.write_to(&mut stream);
                // The client may still be sending: drain briefly so our
                // reply is not destroyed by a TCP reset.
                close_after_drain(&stream);
            }
            return;
        }
    };
    let request_id = req.id.clone();

    // A panicking controller or middleware must cost one request,
    // not a silent connection drop.
    let mut body = match catch_unwind(AssertUnwindSafe(|| process(&mut req, shared))) {
        Ok(b) => b,
        Err(_) => {
            eprintln!("[fornthulani] handler panicked (request {request_id})");
            Body::Buffered(Response::text(
                Status::INTERNAL_SERVER_ERROR,
                "Internal Server Error",
            ))
        }
    };

    finalize(&mut body, &request_id, cfg);
    let _ = body.write_to(&mut stream);
}

/// Global middleware + routing. `before` hooks run in order, `after` hooks
/// in reverse, and only for middleware whose `before` actually ran.
fn process(req: &mut Request, shared: &Shared) -> Body {
    let mw = &shared.middleware;

    for (i, m) in mw.iter().enumerate() {
        match m.before(req) {
            Ok(None) => {}
            Ok(Some(mut resp)) => {
                for m2 in mw[..=i].iter().rev() {
                    m2.after(req, &mut resp);
                }
                return resp.into();
            }
            Err(e) => {
                let mut resp = e.into_response();
                for m2 in mw[..i].iter().rev() {
                    m2.after(req, &mut resp);
                }
                return resp.into();
            }
        }
    }

    match shared.router.dispatch(req) {
        Body::Buffered(mut resp) => {
            for m in mw.iter().rev() {
                m.after(req, &mut resp);
            }
            Body::Buffered(resp)
        }
        other => other,
    }
}

/// Last step before writing: every response, including 404s, parse errors
/// and short-circuits, passes through here exactly once.
fn finalize(body: &mut Body, request_id: &str, cfg: &ServerConfig) {
    if cfg.api_only {
        match body {
            Body::Buffered(resp) => jsonify_error(resp),
            Body::Stream(_) => {}
        }
    }

    let headers = body.headers_mut();
    set_if_absent(headers, "X-Request-Id", request_id);

    if cfg.security_headers {
        set_if_absent(headers, "X-Content-Type-Options", "nosniff");
        set_if_absent(headers, "Referrer-Policy", "no-referrer");
        set_if_absent(headers, "X-Frame-Options", "DENY");
        set_if_absent(headers, "Cross-Origin-Resource-Policy", "same-origin");
        if cfg.api_only {
            set_if_absent(headers, "Cache-Control", "no-store");
            set_if_absent(
                headers,
                "Content-Security-Policy",
                "default-src 'none'; frame-ancestors 'none'",
            );
        }
    }
}

/// In API mode, plain-text error bodies become `{"message": "..."}`.
fn jsonify_error(resp: &mut Response) {
    if resp.status.is_error() && resp.content_type.starts_with("text/plain") {
        let message = String::from_utf8_lossy(&resp.body).into_owned();
        let json = Response::json_message(resp.status, &message);
        resp.content_type = json.content_type;
        resp.body = json.body;
    }
}

fn fresh_id() -> String {
    Request::new("GET", "/").id
}

/// Half-close, then read and discard what the client is still sending
/// (bounded in bytes and in time) so the response is not lost to a RST.
fn close_after_drain(stream: &TcpStream) {
    let _ = stream.shutdown(Shutdown::Write);
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut sink = [0u8; 4096];
    let mut drained = 0usize;
    let mut s = stream;
    while drained < 64 * 1024 {
        let left = match deadline.checked_duration_since(Instant::now()) {
            Some(d) if !d.is_zero() => d,
            _ => break,
        };
        if stream.set_read_timeout(Some(left)).is_err() {
            break;
        }
        match s.read(&mut sink) {
            Ok(0) | Err(_) => break,
            Ok(n) => drained += n,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct AppCfg {
        name: String,
    }

    #[test]
    fn app_config_roundtrip() {
        let router = Router::new();
        let server = Server::new(router).with_app_config(AppCfg {
            name: "bookmark-api".into(),
        });
        let got = server.app_config::<AppCfg>();
        assert_eq!(
            got,
            Some(&AppCfg {
                name: "bookmark-api".into()
            })
        );
    }

    #[test]
    fn app_config_absent_is_none() {
        let router = Router::new();
        let server = Server::new(router);
        assert!(server.app_config::<AppCfg>().is_none());
    }

    #[test]
    fn app_config_wrong_type_is_none() {
        let router = Router::new();
        let server = Server::new(router).with_app_config(AppCfg { name: "x".into() });
        // Ask for a different type: must not panic, must return None.
        assert!(server.app_config::<u32>().is_none());
        assert!(server.app_config::<String>().is_none());
    }
}
