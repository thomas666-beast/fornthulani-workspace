use fornthulani::{Params, Request, Response, Router, Server, Status, ThulaniError};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

fn hi(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::text(Status::OK, "hello"))
}

#[test]
fn shuts_down_cleanly() {
    let mut router = Router::new();
    router.get("/hi", hi);

    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = probe.local_addr().unwrap();
    drop(probe);

    let (handle, join) = Server::new(router).spawn(&addr.to_string()).unwrap();
    thread::sleep(Duration::from_millis(50));

    let res = reqwest::blocking::get(format!("http://{}/hi", addr)).unwrap();
    assert_eq!(res.status(), 200);

    handle.shutdown();
    join.join().unwrap();

    TcpListener::bind(addr).expect("port should be free after shutdown");
}

fn slow(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    thread::sleep(Duration::from_millis(300));
    Ok(Response::text(Status::OK, "done"))
}

#[test]
fn shutdown_waits_for_in_flight_requests() {
    let mut router = Router::new();
    router.get("/slow", slow);

    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = probe.local_addr().unwrap();
    drop(probe);

    let (handle, join) = Server::new(router).spawn(&addr.to_string()).unwrap();
    thread::sleep(Duration::from_millis(50));

    let client = thread::spawn(move || {
        let res = reqwest::blocking::get(format!("http://{addr}/slow")).unwrap();
        (res.status().as_u16(), res.text().unwrap())
    });
    thread::sleep(Duration::from_millis(100)); // the request is now running

    let stopped = std::time::Instant::now();
    handle.shutdown();
    join.join().unwrap(); // returns only after /slow has answered
    assert!(
        stopped.elapsed() >= Duration::from_millis(150),
        "did not wait"
    );

    assert_eq!(client.join().unwrap(), (200, "done".to_string()));
}
