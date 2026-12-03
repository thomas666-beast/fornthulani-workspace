use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_orm::Model;
use fornthulani_plugin_policy::Ability;
use fornthulani_plugin_validate::ValidateExt;

use crate::models::project::Project;
use crate::models::task::Task;
use crate::policies;
use crate::requests::project::{StoreProject, UpdateProject};

// Who may do what is decided in `src/policies/project_policy.rs`.
// Reads are public. To make them private, add `.with(auth::required())`
// to the routes and `policies::authorize(req, Ability::View, &item)?;` here.

/// GET /projects?page=1&per_page=15&sort=-created_at
pub fn index(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let page = req.query_param("page").and_then(|p| p.parse().ok()).unwrap_or(1);
    let per_page = req.query_param("per_page").and_then(|p| p.parse().ok()).unwrap_or(15);

    // `sort` is client input: it must be in this allow-list.
    let results = Project::query()
        .sort_by(req.query_param("sort").as_deref(), &["id", "created_at", "name", "description", "archived"], ("id", "desc"))
        .paginate(page, per_page)?;
    Ok(results.json_response())
}

/// GET /projects/:id
pub fn show(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let item = Project::find_or_fail(params.parse("id")?)?;
    Ok(item.json_response(Status::OK))
}

/// POST /projects
pub fn store(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let user = policies::authorize_class::<Project>(req, Ability::Create)?;
    let input: StoreProject = req.validated()?;
    // The owner comes from the token, never from the request body.
    let mut attrs = serde_json::to_value(&input).map_err(|e| ThulaniError::Internal(e.to_string()))?;
    attrs["user_id"] = serde_json::json!(user.id);
    let item = Project::force_create(&attrs)?;
    Ok(item.json_response(Status::CREATED))
}

/// PUT|PATCH /projects/:id
pub fn update(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let mut item = Project::find_or_fail(params.parse("id")?)?;
    policies::authorize(req, Ability::Update, &item)?;
    let input: UpdateProject = req.validated()?;
    item.update(&changes(req, &input)?)?;
    Ok(item.json_response(Status::OK))
}

/// The columns to write: the fields that were sent, plus `null` for the
/// nullable fields the client explicitly cleared (`{"note": null}`).
fn changes(req: &Request, input: &UpdateProject) -> Result<serde_json::Value, ThulaniError> {
    let mut out = serde_json::to_value(input).map_err(|e| ThulaniError::Internal(e.to_string()))?;
    if let (Some(sent), Some(out)) = (req.input()?.as_object(), out.as_object_mut()) {
        for (key, value) in sent {
            if value.is_null() && UpdateProject::NULLABLE.contains(&key.as_str()) {
                out.insert(key.clone(), serde_json::Value::Null);
            }
        }
    }
    Ok(out)
}

/// DELETE /projects/:id
pub fn destroy(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let item = Project::find_or_fail(params.parse("id")?)?;
    policies::authorize(req, Ability::Delete, &item)?;
    item.delete()?;
    Ok(Response::empty(Status::NO_CONTENT))
}

/// GET /projects/:id/tasks?done=false&page=1
pub fn tasks(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let project = Project::find_or_fail(params.parse("id")?)?;
    let page = req.query_param("page").and_then(|p| p.parse().ok()).unwrap_or(1);
    let done = req.query_param("done").map(|d| d == "true" || d == "1");

    let results = project
        .related::<Task>("tasks")
        .when(done.is_some(), |q| q.where_eq("done", done.unwrap_or(false)))
        .order_by("priority", "desc")
        .order_by("id", "asc")
        .paginate(page, 20)?;
    Ok(results.json_response())
}

/// GET /projects/:id/summary -> the project with its tasks and a count
pub fn summary(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let id: i64 = params.parse("id")?;
    let project = Project::with(&["tasks"])
        .with_count(&["tasks"])
        .where_eq("id", id)
        .first_or_fail()?;
    Ok(project.json_response(Status::OK))
}
