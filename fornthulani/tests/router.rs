use fornthulani::{Body, Params, Request, Resource, Response, Router, Status, ThulaniError};

fn hello(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::text(Status::OK, "hello"))
}

fn buffered(body: Body) -> Response {
    match body {
        Body::Buffered(r) => r,
        _ => panic!("expected buffered response"),
    }
}

#[test]
fn hits_route() {
    let mut r = Router::new();
    r.get("/hi", hello);
    let resp = buffered(r.dispatch(&mut Request::new("GET", "/hi")));
    assert_eq!(resp.status, Status::OK);
    assert_eq!(resp.body, b"hello");
}

#[test]
fn misses_route() {
    let r = Router::new();
    let resp = buffered(r.dispatch(&mut Request::new("GET", "/nope")));
    assert_eq!(resp.status, Status::NOT_FOUND);
}

#[test]
fn method_mismatch_yields_405_with_allow() {
    let mut r = Router::new();
    r.get("/hi", hello);
    r.put("/hi", hello);
    let resp = buffered(r.dispatch(&mut Request::new("POST", "/hi")));
    assert_eq!(resp.status, Status::METHOD_NOT_ALLOWED);
    assert_eq!(resp.get_header("allow"), Some("GET, PUT"));
}

#[test]
fn param_route_matches() {
    fn show(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
        let id: u32 = params.parse("id")?;
        Ok(Response::text(Status::OK, &format!("id={id}")))
    }
    let mut r = Router::new();
    r.get("/user/:id", show);

    let resp = buffered(r.dispatch(&mut Request::new("GET", "/user/42")));
    assert_eq!(resp.status, Status::OK);
    assert_eq!(resp.body, b"id=42");

    let resp = buffered(r.dispatch(&mut Request::new("GET", "/user/abc")));
    assert_eq!(resp.status, Status::BAD_REQUEST);
    // the offending value is not echoed
    assert!(!String::from_utf8_lossy(&resp.body).contains("abc"));
}

#[test]
fn routing_is_case_sensitive() {
    let mut r = Router::new();
    r.get("/admin", hello);
    let resp = buffered(r.dispatch(&mut Request::new("GET", "/ADMIN")));
    assert_eq!(resp.status, Status::NOT_FOUND);
}

#[test]
fn patch_and_resource() {
    let mut r = Router::new();
    r.resource(
        "/posts",
        Resource::new()
            .index(hello)
            .show(hello)
            .store(hello)
            .update(hello)
            .destroy(hello),
    );
    for (m, p) in [
        ("GET", "/posts"),
        ("POST", "/posts"),
        ("GET", "/posts/1"),
        ("PUT", "/posts/1"),
        ("PATCH", "/posts/1"),
        ("DELETE", "/posts/1"),
    ] {
        let resp = buffered(r.dispatch(&mut Request::new(m, p)));
        assert_eq!(resp.status, Status::OK, "{m} {p}");
    }
}

#[test]
fn handler_errors_do_not_leak_internals() {
    fn boom(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
        Err(ThulaniError::Internal("db password is hunter2".into()))
    }
    fn io_boom(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
        std::fs::read("/definitely/not/here/secret.conf")?;
        unreachable!()
    }
    let mut r = Router::new();
    r.get("/a", boom);
    r.get("/b", io_boom);
    for p in ["/a", "/b"] {
        let resp = buffered(r.dispatch(&mut Request::new("GET", p)));
        assert_eq!(resp.status, Status::INTERNAL_SERVER_ERROR);
        assert_eq!(resp.body, b"Internal Server Error");
    }
}
