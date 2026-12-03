use fornthulani::Router;

use crate::controllers::task;
use crate::plugins::auth;

/// Reads are public. Writes need `Authorization: Bearer <token>` from
/// `POST /login`. Remove `.with(auth::required())` to open a route.
pub fn register(router: &mut Router) {
    router.get("/tasks", task::index).name("tasks.index");
    router.get("/tasks/:id", task::show).name("tasks.show");
    router
        .post("/tasks", task::store)
        .with(auth::required())
        .name("tasks.store");
    router
        .put("/tasks/:id", task::update)
        .with(auth::required())
        .name("tasks.update");
    router
        .patch("/tasks/:id", task::update)
        .with(auth::required());
    router
        .delete("/tasks/:id", task::destroy)
        .with(auth::required())
        .name("tasks.destroy");
}
