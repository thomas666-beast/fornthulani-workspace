use fornthulani_plugin_log::{channel, info};
use std::path::PathBuf;

static SETUP: std::sync::OnceLock<(PathBuf, PathBuf)> = std::sync::OnceLock::new();

fn setup() {
    SETUP.get_or_init(|| {
        let dir =
            std::env::temp_dir().join(format!("fornthulani-log-channels-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let app = dir.join("app.log");
        let auth = dir.join("auth.log");
        let _ = std::fs::remove_file(&app);
        let _ = std::fs::remove_file(&auth);
        fornthulani_plugin_log::init(app.display().to_string()).expect("init");
        fornthulani_plugin_log::add_channel("auth", auth.display().to_string())
            .expect("add_channel");
        (app, auth)
    });
}

fn read(p: &PathBuf) -> String {
    std::thread::sleep(std::time::Duration::from_millis(10));
    std::fs::read_to_string(p).unwrap_or_default()
}

#[test]
fn channel_writes_to_its_file_and_mirrors_to_app() {
    setup();
    let (app, auth) = SETUP.get().unwrap();

    channel!("auth").info(format!("user {} logged in", 42));

    let auth_content = read(auth);
    let app_content = read(app);

    assert!(
        auth_content.contains("user 42 logged in"),
        "auth: {auth_content}"
    );
    assert!(
        app_content.contains("[auth] user 42 logged in"),
        "app: {app_content}"
    );
}

#[test]
fn default_channel_does_not_pollute_named_channel() {
    setup();
    let (_, auth) = SETUP.get().unwrap();
    let before = read(auth).len();
    info!("just a default line");
    let after = read(auth).len();
    assert_eq!(before, after, "default channel must not write to auth.log");
}

#[test]
fn unregistered_channel_falls_back_to_app() {
    setup();
    let (app, _) = SETUP.get().unwrap();
    let before = read(app).len();
    channel!("unknown").info("should reach app.log");
    let app_content = read(app);
    assert!(app_content.len() > before);
    assert!(app_content.contains("should reach app.log"));
}
