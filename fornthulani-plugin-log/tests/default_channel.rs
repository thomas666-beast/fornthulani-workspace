use fornthulani::{Params, Request, Response, Router, Server, Status, ThulaniError};
use fornthulani_plugin_log::{error, info, warn};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread;

static LOG_PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

fn setup_once() {
    LOG_PATH.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("fornthulani-log-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.log");
        let _ = std::fs::remove_file(&path);
        fornthulani_plugin_log::init(path.display().to_string()).expect("init");
        path
    });
}

fn read_log() -> String {
    let path = LOG_PATH.get().unwrap();
    // Give the writer a moment; the file is written synchronously but be safe.
    std::thread::sleep(std::time::Duration::from_millis(10));
    std::fs::read_to_string(path).unwrap_or_default()
}

fn hello(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    info!("hello called");
    Ok(Response::text(Status::OK, "ok"))
}

#[test]
fn info_warn_error_go_to_app_log() {
    setup_once();

    info!("info from test");
    warn!("warn from test");
    error!("error from test");

    let content = read_log();
    assert!(
        content.contains("info from test"),
        "missing info: {content}"
    );
    assert!(
        content.contains("warn from test"),
        "missing warn: {content}"
    );
    assert!(
        content.contains("error from test"),
        "missing error: {content}"
    );
    assert!(content.contains(" INFO  "));
    assert!(content.contains(" WARN  "));
    assert!(content.contains("ERROR  "));
}

#[test]
fn http_requests_are_logged() {
    setup_once();

    let mut router = Router::new();
    router.get("/hello", hello);

    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = probe.local_addr().unwrap();
    drop(probe);

    let (handle, join) = Server::new(router)
        .with_middleware(fornthulani_plugin_log::Log::new())
        .spawn(&addr.to_string())
        .unwrap();
    thread::sleep(std::time::Duration::from_millis(50));

    let res = reqwest::blocking::get(format!("http://{addr}/hello")).unwrap();
    assert_eq!(res.status(), 200);

    handle.shutdown();
    join.join().unwrap();

    let content = read_log();
    assert!(
        content.contains("GET /hello"),
        "missing request line: {content}"
    );
    assert!(content.contains("id="), "missing request id: {content}");
}
