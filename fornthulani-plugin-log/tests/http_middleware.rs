use fornthulani::{Params, Request, Response, Router, Server, Status, ThulaniError};
use fornthulani_plugin_log::Log;
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread;

static PATHS: std::sync::OnceLock<(PathBuf, PathBuf)> = std::sync::OnceLock::new();

fn setup() {
    PATHS.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("fornthulani-log-http-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let app = dir.join("app.log");
        let http = dir.join("http.log");
        let _ = std::fs::remove_file(&app);
        let _ = std::fs::remove_file(&http);
        fornthulani_plugin_log::init(app.display().to_string()).expect("init");
        fornthulani_plugin_log::add_channel("http", http.display().to_string())
            .expect("add_channel");
        (app, http)
    });
}

fn read(p: &PathBuf) -> String {
    std::thread::sleep(std::time::Duration::from_millis(10));
    std::fs::read_to_string(p).unwrap_or_default()
}

fn hello(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    Ok(Response::text(Status::OK, "ok"))
}

fn spawn_with_mw(mw: Log) -> (String, fornthulani::ServerHandle, thread::JoinHandle<()>) {
    let mut router = Router::new();
    router.get("/hello", hello);
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = probe.local_addr().unwrap();
    drop(probe);
    let (h, j) = Server::new(router)
        .with_middleware(mw)
        .spawn(&addr.to_string())
        .unwrap();
    thread::sleep(std::time::Duration::from_millis(50));
    (format!("http://{addr}"), h, j)
}

#[test]
fn default_log_middleware_writes_to_app() {
    setup();
    let (app, _) = PATHS.get().unwrap();
    let before = read(app).len();

    let (base, handle, join) = spawn_with_mw(Log::new());
    let res = reqwest::blocking::get(format!("{base}/hello")).unwrap();
    assert_eq!(res.status(), 200);
    handle.shutdown();
    join.join().unwrap();

    let after = read(app);
    assert!(after.len() > before);
    assert!(after.contains("GET /hello"));
}

#[test]
fn channeled_log_middleware_writes_to_both_files() {
    setup();
    let (app, http) = PATHS.get().unwrap();
    let app_before = read(app).len();
    let http_before = read(http).len();

    let (base, handle, join) = spawn_with_mw(Log::new().channel("http"));
    let res = reqwest::blocking::get(format!("{base}/hello")).unwrap();
    assert_eq!(res.status(), 200);
    handle.shutdown();
    join.join().unwrap();

    let http_after = read(http);
    let app_after = read(app);

    assert!(http_after.len() > http_before, "http.log missing line");
    assert!(http_after.contains("GET /hello"));
    assert!(
        !http_after.contains("[http]"),
        "http.log lines should not have prefix"
    );
    assert!(app_after.len() > app_before, "app.log should mirror");
    assert!(app_after.contains("[http] GET /hello"));
}
