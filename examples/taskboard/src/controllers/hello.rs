use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_json_body::JsonBody;
use serde::{Deserialize, Serialize};

use crate::services::hello_service;

pub fn hello(_: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let greeting = hello_service::greet("fornthulani");
    Ok(Response::json(Status::OK, &greeting))
}

/// Unknown fields are rejected, so typos never pass silently.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Echo {
    pub message: String,
}

/// `POST /echo {"message":"hi"}`: 415 if not JSON, 400 if malformed.
pub fn echo(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: Echo = req.json()?;
    Ok(Response::json(Status::OK, &input))
}
