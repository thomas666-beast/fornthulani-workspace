use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

/// Input for `POST /projects`.
#[derive(Debug, Serialize, Deserialize)]
pub struct StoreProject {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
}

impl FormRequest for StoreProject {
    fn rules() -> Rules {
        Rules::new()
            .field("name", "required|string|max:255")
            .field("description", "nullable|string")
            .field("archived", "nullable|boolean")
    }

    // Return false to answer 403 before validating:
    // fn authorize(req: &fornthulani::Request) -> bool { req.bearer_token().is_some() }
}

/// Input for `PUT|PATCH /projects/:id`. Only the fields that were sent
/// are validated and written.
#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateProject {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
}

impl UpdateProject {
    /// Fields a client may clear by sending `null`.
    pub const NULLABLE: &'static [&'static str] = &["description"];
}

impl FormRequest for UpdateProject {
    fn rules() -> Rules {
        Rules::new()
            .field("name", "sometimes|required|string|max:255")
            .field("description", "sometimes|nullable|string")
            .field("archived", "sometimes|required|boolean")
    }
}
