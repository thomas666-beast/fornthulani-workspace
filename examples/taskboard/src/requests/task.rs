use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

/// Input for `POST /tasks`.
#[derive(Debug, Serialize, Deserialize)]
pub struct StoreTask {
    pub project_id: i64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_on: Option<String>,
    pub priority: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate_hours: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<serde_json::Value>,
}

impl FormRequest for StoreTask {
    fn rules() -> Rules {
        Rules::new()
            .field("project_id", "required|integer|exists:projects,id")
            .field("title", "required|string|max:255")
            .field("notes", "nullable|string")
            .field("due_on", "nullable|date")
            .field("priority", "required|integer")
            .field("done", "nullable|boolean")
            .field("estimate_hours", "nullable|numeric")
            .field("labels", "nullable|array")
    }

    // Return false to answer 403 before validating:
    // fn authorize(req: &fornthulani::Request) -> bool { req.bearer_token().is_some() }
}

/// Input for `PUT|PATCH /tasks/:id`. Only the fields that were sent
/// are validated and written.
#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateTask {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate_hours: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<serde_json::Value>,
}

impl UpdateTask {
    /// Fields a client may clear by sending `null`.
    pub const NULLABLE: &'static [&'static str] = &["notes", "due_on", "estimate_hours", "labels"];
}

impl FormRequest for UpdateTask {
    fn rules() -> Rules {
        Rules::new()
            .field("project_id", "sometimes|required|integer|exists:projects,id")
            .field("title", "sometimes|required|string|max:255")
            .field("notes", "sometimes|nullable|string")
            .field("due_on", "sometimes|nullable|date")
            .field("priority", "sometimes|required|integer")
            .field("done", "sometimes|required|boolean")
            .field("estimate_hours", "sometimes|nullable|numeric")
            .field("labels", "sometimes|nullable|array")
    }
}
