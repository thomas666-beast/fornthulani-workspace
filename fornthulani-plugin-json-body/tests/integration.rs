use fornthulani::{Params, Request, Response, Router, Server, Status, ThulaniError};
use fornthulani_plugin_json_body::JsonBody;
use serde::{Deserialize, Serialize};
use std::net::TcpListener;
use std::thread;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Item {
    sku: String,
    qty: u32,
}

fn handler(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let item: Item = req.json()?;
    Ok(Response::json(Status::OK, &item))
}

fn spawn_echo() -> (String, fornthulani::ServerHandle, thread::JoinHandle<()>) {
    let mut router = Router::new();
    router.post("/echo", handler);

    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = probe.local_addr().unwrap();
    drop(probe);

    let (handle, join) = Server::new(router).spawn(&addr.to_string()).unwrap();
    thread::sleep(std::time::Duration::from_millis(50));
    (format!("http://{addr}"), handle, join)
}

#[test]
fn accepts_valid_json() {
    let (base, handle, join) = spawn_echo();

    let client = reqwest::blocking::Client::new();
    let res = client
        .post(format!("{base}/echo"))
        .header("content-type", "application/json")
        .body(r#"{"sku":"ABC","qty":3}"#)
        .send()
        .unwrap();
    assert_eq!(res.status(), 200);

    let body: Item = res.json().unwrap();
    assert_eq!(
        body,
        Item {
            sku: "ABC".into(),
            qty: 3
        }
    );

    handle.shutdown();
    join.join().unwrap();
}

#[test]
fn rejects_wrong_content_type() {
    let (base, handle, join) = spawn_echo();

    let client = reqwest::blocking::Client::new();
    let res = client
        .post(format!("{base}/echo"))
        .header("content-type", "text/plain")
        .body(r#"{"sku":"ABC","qty":3}"#)
        .send()
        .unwrap();
    assert_eq!(res.status(), 415);
    assert!(res.text().unwrap().contains("application/json"));

    handle.shutdown();
    join.join().unwrap();
}

#[test]
fn rejects_invalid_json() {
    let (base, handle, join) = spawn_echo();

    let client = reqwest::blocking::Client::new();
    let res = client
        .post(format!("{base}/echo"))
        .header("content-type", "application/json")
        .body("{ not json")
        .send()
        .unwrap();
    assert_eq!(res.status(), 400);
    assert!(res.text().unwrap().contains("invalid json"));

    handle.shutdown();
    join.join().unwrap();
}

#[test]
fn media_type_matching_is_exact() {
    let (base, handle, join) = spawn_echo();
    let client = reqwest::blocking::Client::new();
    let body = r#"{"sku":"ABC","qty":3}"#;

    // parameters and case are fine
    for ct in [
        "Application/JSON; charset=utf-8",
        "application/vnd.api+json",
    ] {
        let res = client
            .post(format!("{base}/echo"))
            .header("content-type", ct)
            .body(body)
            .send()
            .unwrap();
        assert_eq!(res.status(), 200, "{ct}");
    }

    // look-alikes are not
    for ct in ["application/jsonp", "application/json-seq", "text/json"] {
        let res = client
            .post(format!("{base}/echo"))
            .header("content-type", ct)
            .body(body)
            .send()
            .unwrap();
        assert_eq!(res.status(), 415, "{ct}");
    }

    handle.shutdown();
    join.join().unwrap();
}
