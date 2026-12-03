use fornthulani::Router;

use crate::controllers::project;
use crate::plugins::auth;

/// Reads are public. Writes need `Authorization: Bearer <token>` from
/// `POST /login`. Remove `.with(auth::required())` to open a route.
pub fn register(router: &mut Router) {
    router.get("/projects", project::index).name("projects.index");
    router.get("/projects/:id", project::show).name("projects.show");
    router.get("/projects/:id/tasks", project::tasks).name("projects.tasks");
    router.get("/projects/:id/summary", project::summary).name("projects.summary");
    router
        .post("/projects", project::store)
        .with(auth::required())
        .name("projects.store");
    router
        .put("/projects/:id", project::update)
        .with(auth::required())
        .name("projects.update");
    router
        .patch("/projects/:id", project::update)
        .with(auth::required());
    router
        .delete("/projects/:id", project::destroy)
        .with(auth::required())
        .name("projects.destroy");
}
