//! End-to-end checks of the hardening: raw sockets, so we can send things
//! a well-behaved HTTP client never would.

use fornthulani::{Params, Request, Response, Router, Server, ServerConfig, Status, ThulaniError};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

fn ok(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::text(Status::OK, "ok"))
}

fn echo_len(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::text(Status::OK, &req.body.len().to_string()))
}

fn panics(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    panic!("handler bug");
}

fn evil_header(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::text(Status::OK, "x").header("X-Test", "a\r\nSet-Cookie: pwned=1"))
}

fn start(cfg: ServerConfig) -> (String, fornthulani::ServerHandle, thread::JoinHandle<()>) {
    let mut router = Router::new();
    router.get("/ok", ok);
    router.post("/len", echo_len);
    router.get("/panic", panics);
    router.get("/evil", evil_header);

    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = probe.local_addr().unwrap();
    drop(probe);

    let (h, j) = Server::with_config(router, cfg)
        .spawn(&addr.to_string())
        .unwrap();
    thread::sleep(Duration::from_millis(50));
    (addr.to_string(), h, j)
}

fn raw(addr: &str, req: &[u8]) -> String {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(req).unwrap();
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

fn status_line(resp: &str) -> &str {
    resp.lines().next().unwrap_or("")
}

#[test]
fn oversized_content_length_gets_413_without_reading_body() {
    let (addr, h, j) = start(ServerConfig::default().max_body_bytes(1024));
    let r = raw(
        &addr,
        b"POST /len HTTP/1.1\r\nHost: x\r\nContent-Length: 99999999999\r\n\r\n",
    );
    assert!(status_line(&r).contains("413"), "{r}");
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn body_over_limit_is_413_body_under_is_ok() {
    let (addr, h, j) = start(ServerConfig::default().max_body_bytes(8));
    let r = raw(
        &addr,
        b"POST /len HTTP/1.1\r\nHost: x\r\nContent-Length: 9\r\n\r\n123456789",
    );
    assert!(status_line(&r).contains("413"), "{r}");
    let r = raw(
        &addr,
        b"POST /len HTTP/1.1\r\nHost: x\r\nContent-Length: 8\r\n\r\n12345678",
    );
    assert!(status_line(&r).contains("200"), "{r}");
    assert!(r.ends_with('8'));
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn smuggling_attempts_are_rejected() {
    let (addr, h, j) = start(ServerConfig::default());
    let r = raw(
        &addr,
        b"POST /len HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
    );
    assert!(status_line(&r).contains("400"), "{r}");
    let r = raw(
        &addr,
        b"POST /len HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\nContent-Length: 4\r\n\r\nabcd",
    );
    assert!(status_line(&r).contains("400"), "{r}");
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn path_traversal_shapes_are_rejected() {
    let (addr, h, j) = start(ServerConfig::default());
    for p in ["/a/../ok", "/%2e%2e/ok", "/ok%2F..%2F", "/ok%00"] {
        let r = raw(
            &addr,
            format!("GET {p} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes(),
        );
        assert!(status_line(&r).contains("400"), "{p}: {r}");
    }
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn query_string_does_not_break_routing() {
    let (addr, h, j) = start(ServerConfig::default());
    let r = raw(&addr, b"GET /ok?x=1&y=2 HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(status_line(&r).contains("200"), "{r}");
    let r = raw(&addr, b"GET //ok/ HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(status_line(&r).contains("200"), "{r}");
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn slowloris_is_cut_off() {
    let cfg = ServerConfig::default().header_timeout(Duration::from_millis(300));
    let (addr, h, j) = start(cfg);
    let mut s = TcpStream::connect(&addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    // Dribble a header one byte at a time; never finish it.
    s.write_all(b"GET /ok HTTP/1.1\r\nHost: x\r\nX-Slow: ")
        .unwrap();
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(100));
        if s.write_all(b"a").is_err() {
            break;
        }
    }
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    let r = String::from_utf8_lossy(&out);
    assert!(status_line(&r).contains("408"), "{r}");
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn handler_panic_is_a_500_and_server_survives() {
    let (addr, h, j) = start(ServerConfig::default());
    let r = raw(&addr, b"GET /panic HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(status_line(&r).contains("500"), "{r}");
    assert!(!r.contains("handler bug"));
    let r = raw(&addr, b"GET /ok HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(status_line(&r).contains("200"), "{r}");
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn response_splitting_is_neutralised() {
    let (addr, h, j) = start(ServerConfig::default());
    let r = raw(&addr, b"GET /evil HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(!r.contains("\r\nSet-Cookie"), "{r}");
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn security_headers_and_request_id_present() {
    let (addr, h, j) = start(ServerConfig::default());
    let r = raw(
        &addr,
        b"GET /ok HTTP/1.1\r\nHost: x\r\nX-Request-Id: abc-123\r\n\r\n",
    )
    .to_ascii_lowercase();
    assert!(r.contains("x-content-type-options: nosniff"), "{r}");
    assert!(r.contains("referrer-policy: no-referrer"), "{r}");
    assert!(r.contains("x-request-id: abc-123"), "{r}");
    // 404s get them too
    let r = raw(&addr, b"GET /missing HTTP/1.1\r\nHost: x\r\n\r\n").to_ascii_lowercase();
    assert!(r.contains("x-content-type-options: nosniff"), "{r}");
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn hostile_request_id_is_replaced() {
    let (addr, h, j) = start(ServerConfig::default());
    let r = raw(
        &addr,
        b"GET /ok HTTP/1.1\r\nHost: x\r\nX-Request-Id: bad id with spaces\r\n\r\n",
    );
    assert!(!r.contains("bad id with spaces"), "{r}");
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn api_mode_returns_json_errors_and_api_headers() {
    let (addr, h, j) = start(ServerConfig::production());
    let r = raw(&addr, b"GET /missing HTTP/1.1\r\nHost: x\r\n\r\n");
    let lower = r.to_ascii_lowercase();
    assert!(status_line(&r).contains("404"), "{r}");
    assert!(lower.contains("content-type: application/json"), "{r}");
    assert!(lower.contains("cache-control: no-store"), "{r}");
    assert!(
        lower.contains("content-security-policy: default-src 'none'"),
        "{r}"
    );
    assert!(r.contains(r#"{"message":"Not Found"}"#), "{r}");

    // malformed request in API mode is JSON too
    let r = raw(&addr, b"GET /a/../b HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.to_ascii_lowercase().contains("application/json"), "{r}");

    // 500 does not leak
    let r = raw(&addr, b"GET /panic HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.contains(r#"{"message":"Internal Server Error"}"#), "{r}");
    h.shutdown();
    j.join().unwrap();
}

#[test]
fn connection_cap_sheds_load_with_503() {
    let (addr, h, j) = start(ServerConfig::default().max_connections(2));
    // Hold two connections open without finishing their requests.
    let _a = TcpStream::connect(&addr).unwrap();
    let _b = TcpStream::connect(&addr).unwrap();
    thread::sleep(Duration::from_millis(200));
    let r = raw(&addr, b"GET /ok HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(status_line(&r).contains("503"), "{r}");
    h.shutdown();
    j.join().unwrap();
}
