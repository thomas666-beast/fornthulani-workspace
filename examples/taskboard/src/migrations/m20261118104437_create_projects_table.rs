use fornthulani_plugin_orm::{Executor, OrmResult, Schema};

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::create(db, "projects", |t| {
        t.id();
        t.foreign_id("user_id").constrained("users").cascade_on_delete();
        t.index(&["user_id"]);
        t.string("name", 255);
        t.text("description").nullable();
        t.boolean("archived").default(false);
        t.timestamps();
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::drop_if_exists(db, "projects")
}
