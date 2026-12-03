use fornthulani_plugin_orm::Model;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Option<i64>,
    pub email: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl Model for User {
    const TABLE: &'static str = "users";
    const FILLABLE: &'static [&'static str] = &["email", "password_hash"];
    const HIDDEN: &'static [&'static str] = &["password_hash"];

    fn id(&self) -> Option<i64> {
        self.id
    }
}
