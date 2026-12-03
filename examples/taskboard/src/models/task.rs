use fornthulani_plugin_orm::{Cast, Model, Relation};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: Option<i64>,
    pub project_id: i64,
    pub title: String,
    pub notes: Option<String>,
    pub due_on: Option<String>,
    pub priority: i64,
    pub done: bool,
    pub estimate_hours: Option<f64>,
    pub labels: Option<serde_json::Value>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl Model for Task {
    const TABLE: &'static str = "tasks";

    /// Mass-assignment allow-list: only these keys can be set through
    /// `create()` / `update()`. Add a column here deliberately.
    const FILLABLE: &'static [&'static str] = &["project_id", "title", "notes", "due_on", "priority", "done", "estimate_hours", "labels"];

    /// Columns removed from `public_json()` (e.g. "password").
    const HIDDEN: &'static [&'static str] = &[];

    /// `bool` columns (SQLite stores 0/1).
    const BOOLS: &'static [&'static str] = &["done"];

    /// How columns are converted when read and written.
    const CASTS: &'static [(&'static str, Cast)] = &[("due_on", Cast::Date), ("estimate_hours", Cast::Float), ("labels", Cast::Json)];

    fn id(&self) -> Option<i64> {
        self.id
    }

    fn relations() -> Vec<Relation> {
        vec![Relation::belongs_to::<crate::models::project::Project>("project", "project_id")]
    }
}
