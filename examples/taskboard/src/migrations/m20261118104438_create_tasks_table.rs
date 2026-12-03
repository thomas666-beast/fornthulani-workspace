use fornthulani_plugin_orm::{Executor, OrmResult, Schema};

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::create(db, "tasks", |t| {
        t.id();
        t.foreign_id("project_id").constrained("projects").cascade_on_delete();
        t.index(&["project_id"]);
        t.string("title", 255);
        t.text("notes").nullable();
        t.date("due_on").nullable();
        t.integer("priority");
        t.boolean("done").default(false);
        t.decimal("estimate_hours", 12, 2).nullable();
        t.json("labels").nullable();
        t.timestamps();
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::drop_if_exists(db, "tasks")
}
