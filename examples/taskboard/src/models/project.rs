use fornthulani_plugin_orm::{Model, Relation};

use crate::models::task::Task;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: Option<i64>,
    /// Owner (`users.id`). Not fillable: set from the signed-in user.
    pub user_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub archived: bool,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,

    /// Filled by `.with(&["tasks"])` or `project.load(&["tasks"])`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks: Option<Vec<Task>>,
    /// Filled by `.with_count(&["tasks"])`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks_count: Option<i64>,
}

impl Model for Project {
    const TABLE: &'static str = "projects";

    /// Mass-assignment allow-list: only these keys can be set through
    /// `create()` / `update()`. Add a column here deliberately.
    const FILLABLE: &'static [&'static str] = &["name", "description", "archived"];

    /// Columns removed from `public_json()` (e.g. "password").
    const HIDDEN: &'static [&'static str] = &[];

    /// `bool` columns (SQLite stores 0/1).
    const BOOLS: &'static [&'static str] = &["archived"];

    fn id(&self) -> Option<i64> {
        self.id
    }

    fn relations() -> Vec<Relation> {
        vec![Relation::has_many::<Task>("tasks", "project_id")]
    }
}
