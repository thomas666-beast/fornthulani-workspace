use fornthulani::Router;
use fornthulani_plugin_auth::prelude::Jwt;

use crate::routes;

pub fn build_router(jwt: Jwt) -> Router {
    let mut router = Router::new();
    routes::register(&mut router, jwt);
    router
}
