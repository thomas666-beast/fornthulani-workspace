//! End-to-end over real TCP: the full middleware stack inside a running
//! fornthulani server.

use fornthulani::{Params, Request, Response, Router, Server, Status, ThulaniError};
use fornthulani_plugin_auth::prelude::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

const JWT_KEY: &[u8] = b"jwt-secret-jwt-secret-jwt-secret";
const CSRF_KEY: &[u8] = b"csrf-secret-csrf-secret-csrf-sec";

fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let s = req.session()?;
    s.regenerate();
    s.insert("uid", 7)?;
    let t = req.jwt()?.issue("7", NoClaims {})?;
    Ok(Response::json(
        Status::OK,
        &serde_json::json!({ "token": t }),
    ))
}

fn me(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let uid: i64 = req
        .session()?
        .get("uid")
        .ok_or_else(|| ThulaniError::Unauthorized("no".into()))?;
    Ok(Response::json(Status::OK, &uid))
}

fn form(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::text(Status::OK, req.csrf_token()?))
}

fn api_me(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::json(Status::OK, &req.claims::<NoClaims>()?.sub))
}

fn svc(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::text(Status::OK, req.api_key_id()?))
}

fn start() -> String {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let addr = format!("127.0.0.1:{port}");
    let jwt = Jwt::new(JWT_KEY).unwrap();

    let mut r = Router::new();
    r.get("/form", form);
    r.post("/login", login).with(RateLimit::per_minute(3));
    r.get("/me", me);
    r.get("/api/me", api_me)
        .with(JwtAuth::<NoClaims>::new(jwt.clone()));
    r.get("/svc", svc)
        .with(ApiKeyAuth::new(ApiKeys::new().with_key("billing", "k-123")));

    let server = Server::api(r)
        .with_middleware(SessionLayer::new(MemoryStore::new()))
        .with_middleware(Csrf::new(CSRF_KEY).unwrap().exempt("/api/"))
        .with_middleware(Provide(jwt));
    let (_h, _j) = server.spawn(&addr).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    addr
}

struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Reply {
    fn cookie(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("set-cookie"))
            .filter_map(|(_, v)| v.split(';').next())
            .find(|p| p.starts_with(&format!("{name}=")))
            .map(|p| p.split_once('=').unwrap().1.to_string())
    }
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn send(addr: &str, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Reply {
    let mut s = TcpStream::connect(addr).unwrap();
    let mut raw = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        raw.push_str(&format!("{k}: {v}\r\n"));
    }
    raw.push_str("\r\n");
    raw.push_str(body);
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap();
    let mut lines = head.lines();
    let status = lines.next().unwrap()[9..12].parse().unwrap();
    let headers = lines
        .filter_map(|l| l.split_once(": "))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Reply {
        status,
        headers,
        body: body.to_string(),
    }
}

#[test]
fn browser_flow_session_csrf_and_jwt() {
    let a = start();

    // 1. GET a form: CSRF cookie issued, no session yet.
    let r = send(&a, "GET", "/form", &[], "");
    assert_eq!(r.status, 200);
    let csrf = r.cookie("__Host-csrf").expect("csrf cookie");
    assert_eq!(r.body, csrf);
    assert!(r.cookie("__Host-sid").is_none());

    // 2. POST without token -> 403 (JSON in api mode).
    let r = send(&a, "POST", "/login", &[], "");
    assert_eq!(r.status, 403);
    assert!(r.body.contains("\"message\""));

    // 3. POST with cookie + header -> session + new bound CSRF token + JWT.
    let ck = format!("__Host-csrf={csrf}");
    let r = send(
        &a,
        "POST",
        "/login",
        &[("Cookie", &ck), ("X-CSRF-Token", &csrf)],
        "",
    );
    assert_eq!(r.status, 200, "{}", r.body);
    let sid = r.cookie("__Host-sid").expect("session cookie");
    let csrf2 = r.cookie("__Host-csrf").expect("csrf rotated on login");
    assert_ne!(csrf, csrf2);
    assert_eq!(r.header("Cache-Control"), Some("no-store"));
    assert!(r.header("RateLimit-Remaining").is_some());
    let token: serde_json::Value = serde_json::from_str(&r.body).unwrap();
    let token = token["token"].as_str().unwrap().to_string();

    // 4. Session works.
    let r = send(
        &a,
        "GET",
        "/me",
        &[("Cookie", &format!("__Host-sid={sid}"))],
        "",
    );
    assert_eq!((r.status, r.body.as_str()), (200, "7"));

    // 5. Old CSRF token no longer valid for the new session.
    let ck = format!("__Host-sid={sid}; __Host-csrf={csrf}");
    let r = send(
        &a,
        "POST",
        "/login",
        &[("Cookie", &ck), ("X-CSRF-Token", &csrf)],
        "",
    );
    assert_eq!(r.status, 403);

    // 6. JWT route (CSRF-exempt).
    let auth = format!("Bearer {token}");
    let r = send(&a, "GET", "/api/me", &[("Authorization", &auth)], "");
    assert_eq!((r.status, r.body.as_str()), (200, "\"7\""));
    let r = send(
        &a,
        "GET",
        "/api/me",
        &[("Authorization", "Bearer x.y.z")],
        "",
    );
    assert_eq!(r.status, 401);
    assert!(r.header("WWW-Authenticate").unwrap().starts_with("Bearer"));
}

#[test]
fn login_rate_limited_and_api_key() {
    let a = start();
    let csrf = send(&a, "GET", "/form", &[], "")
        .cookie("__Host-csrf")
        .unwrap();
    let ck = format!("__Host-csrf={csrf}");
    let codes: Vec<u16> = (0..5)
        .map(|_| {
            send(
                &a,
                "POST",
                "/login",
                &[("Cookie", &ck), ("X-CSRF-Token", &csrf)],
                "",
            )
            .status
        })
        .collect();
    assert_eq!(codes, [200, 200, 200, 429, 429]);
    let r = send(
        &a,
        "POST",
        "/login",
        &[("Cookie", &ck), ("X-CSRF-Token", &csrf)],
        "",
    );
    assert!(r.header("Retry-After").is_some());

    let r = send(&a, "GET", "/svc", &[("X-API-Key", "k-123")], "");
    assert_eq!((r.status, r.body.as_str()), (200, "billing"));
    assert_eq!(
        send(&a, "GET", "/svc", &[("X-API-Key", "k-124")], "").status,
        401
    );
    assert_eq!(send(&a, "GET", "/svc", &[], "").status, 401);
}
