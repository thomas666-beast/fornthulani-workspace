/// `file("hello", "hello", "hello")` for `g route hello`;
/// `file("admin::stats", "stats", "admin.stats")` for `g route admin/stats`
/// (the folder's `router.group("/admin", ..)` adds the URL prefix).
pub fn file(ctrl_mod: &str, leaf: &str, route_name: &str) -> String {
    format!(
        r#"use fornthulani::Router;

use crate::controllers::{ctrl_mod};

pub fn register(router: &mut Router) {{
    router.get("/{leaf}", {leaf}::{leaf}).name("{route_name}");
}}
"#
    )
}

/// `src/routes/<folder>/mod.rs`: every route of the folder, under one prefix.
/// `prefix` is this level (`/shop`), `full` the whole URL (`/admin/shop`).
pub fn group(prefix: &str, full: &str) -> String {
    format!(
        r#"//! Routes under `{full}`. `fornthulani g` adds the routes of this folder
//! below; put middleware shared by the whole folder on its routes
//! (e.g. `.with(auth::required())`) or check a policy in the controllers.

use fornthulani::Router;

pub fn register(router: &mut Router) {{
    router.group("{prefix}", |router| {{
        // fornthulani:group-register
    }});
}}
"#
    )
}
