use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_orm::Model;
use fornthulani_plugin_policy::Ability;
use fornthulani_plugin_validate::ValidateExt;

use crate::models::task::Task;
use crate::policies;
use crate::policies::task_policy::owns_project;
use crate::requests::task::{StoreTask, UpdateTask};

// Who may do what is decided in `src/policies/task_policy.rs`.
// Reads are public. To make them private, add `.with(auth::required())`
// to the routes and `policies::authorize(req, Ability::View, &item)?;` here.

/// GET /tasks?page=1&per_page=15&sort=-created_at
pub fn index(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let page = req.query_param("page").and_then(|p| p.parse().ok()).unwrap_or(1);
    let per_page = req.query_param("per_page").and_then(|p| p.parse().ok()).unwrap_or(15);

    // `sort` is client input: it must be in this allow-list.
    let results = Task::query()
        .sort_by(req.query_param("sort").as_deref(), &["id", "created_at", "project_id", "title", "notes", "due_on", "priority", "done", "estimate_hours"], ("id", "desc"))
        .paginate(page, per_page)?;
    Ok(results.json_response())
}

/// GET /tasks/:id
pub fn show(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let item = Task::find_or_fail(params.parse("id")?)?;
    Ok(item.json_response(Status::OK))
}

/// POST /tasks
pub fn store(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let user = policies::authorize_class::<Task>(req, Ability::Create)?;
    let input: StoreTask = req.validated()?;
    // A task can only be added to one of your own projects.
    owns_project(&user, input.project_id).into_result()?;
    let item = Task::create(&input)?;
    Ok(item.json_response(Status::CREATED))
}

/// PUT|PATCH /tasks/:id
pub fn update(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let mut item = Task::find_or_fail(params.parse("id")?)?;
    let user = policies::authorize(req, Ability::Update, &item)?;
    let input: UpdateTask = req.validated()?;
    // Moving a task: the new project must be yours too.
    if let Some(project_id) = input.project_id {
        owns_project(&user, project_id).into_result()?;
    }
    item.update(&changes(req, &input)?)?;
    Ok(item.json_response(Status::OK))
}

/// The columns to write: the fields that were sent, plus `null` for the
/// nullable fields the client explicitly cleared (`{"note": null}`).
fn changes(req: &Request, input: &UpdateTask) -> Result<serde_json::Value, ThulaniError> {
    let mut out = serde_json::to_value(input).map_err(|e| ThulaniError::Internal(e.to_string()))?;
    if let (Some(sent), Some(out)) = (req.input()?.as_object(), out.as_object_mut()) {
        for (key, value) in sent {
            if value.is_null() && UpdateTask::NULLABLE.contains(&key.as_str()) {
                out.insert(key.clone(), serde_json::Value::Null);
            }
        }
    }
    Ok(out)
}

/// DELETE /tasks/:id
pub fn destroy(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let item = Task::find_or_fail(params.parse("id")?)?;
    policies::authorize(req, Ability::Delete, &item)?;
    item.delete()?;
    Ok(Response::empty(Status::NO_CONTENT))
}
