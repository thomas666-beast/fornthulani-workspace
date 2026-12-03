use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

/// Input for `POST /register`.
#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterInput {
    pub email: String,
    pub password: String,
}

impl FormRequest for RegisterInput {
    fn rules() -> Rules {
        Rules::new()
            .field("email", "required|email|max:255|unique:users,email")
            // `confirmed`: the client must also send `password_confirmation`
            .field("password", "required|string|min:12|max:128|confirmed")
    }
}
