use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_auth::prelude::*;
use fornthulani_plugin_orm::Model;
use fornthulani_plugin_validate::ValidateExt;
use serde_json::json;

use crate::models::user::User;
use crate::requests::login::LoginInput;
use crate::requests::register::RegisterInput;

pub fn login(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: LoginInput = req.validated()?;

    let hasher = req.provided::<PasswordHasher>()?;
    let user = User::query().where_eq("email", input.email.clone()).first()?;

    let ok = match &user {
        Some(u) => hasher.verify(&input.password, &u.password_hash),
        None => hasher.verify_dummy(&input.password),
    };

    let user = user
        .filter(|_| ok)
        .ok_or_else(|| ThulaniError::Unauthorized("invalid credentials".into()))?;

    let id = user.id.unwrap_or(0);
    let token = req.jwt()?.issue(&id.to_string(), NoClaims {})?;

    Ok(Response::json(
        Status::OK,
        &json!({
            "token": token,
            "token_type": "Bearer",
            "expires_in": crate::config::get().auth.token_ttl_secs,
        }),
    ))
}

pub fn me(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let user = crate::plugins::auth::user(req)?;
    Ok(Response::json(Status::OK, &user.public_json()))
}

/// POST /register -> 201 with the new user (without the password hash).
pub fn register(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let input: RegisterInput = req.validated()?;
    let hasher = req.provided::<PasswordHasher>()?;
    let user = User::create(&json!({
        "email": input.email.to_lowercase(),
        "password_hash": hasher.hash(&input.password)?,
    }))?;
    Ok(user.json_response(Status::CREATED))
}
