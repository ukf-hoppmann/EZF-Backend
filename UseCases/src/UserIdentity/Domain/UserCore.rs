use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };

#[derive(Default, Debug, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct UserCore {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub first_name: String,
    pub last_name: String,
    pub api_key: Option<String>,
}
