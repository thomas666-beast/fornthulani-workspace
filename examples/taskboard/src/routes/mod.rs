pub mod auth;
pub mod hello;
pub mod project;
pub mod task;

use fornthulani::Router;
use fornthulani_plugin_auth::prelude::Jwt;

pub fn register(router: &mut Router, jwt: Jwt) {
    hello::register(router);
    task::register(router);
    project::register(router);
    auth::register(router, jwt);
}
