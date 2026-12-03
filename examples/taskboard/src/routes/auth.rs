use fornthulani::Router;
use fornthulani_plugin_auth::prelude::*;

use crate::controllers::auth;

pub fn register(router: &mut Router, jwt: Jwt) {
    router
        .post("/login", auth::login)
        .with(RateLimit::per_minute(crate::config::get().auth.login_rate_per_minute))
        .name("login");
    router
        .post("/register", auth::register)
        .with(RateLimit::per_minute(crate::config::get().auth.login_rate_per_minute))
        .name("register");
    router
        .get("/me", auth::me)
        .with(JwtAuth::<NoClaims>::new(jwt))
        .name("me");
}
