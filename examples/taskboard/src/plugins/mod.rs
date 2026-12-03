pub mod auth;
pub mod cors;
pub mod logging;

use fornthulani::Server;
use fornthulani_plugin_auth::prelude::Jwt;

pub fn register(server: Server, jwt: Jwt) -> Server {
    logging::init_from_server(&server);
    let server = server.with_middleware(logging::middleware());
    let server = cors::apply(server, crate::config::get());
    auth::init_from_server(server, jwt)
}
