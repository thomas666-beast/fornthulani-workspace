use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

impl FormRequest for LoginInput {
    fn rules() -> Rules {
        Rules::new()
            .field("email", "required|email|max:255")
            .field("password", "required|string|min:8")
    }
}
