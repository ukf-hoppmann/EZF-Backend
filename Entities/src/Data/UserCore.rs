use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[repr(C)]
#[derive(Default, Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UserCore {
    #[serde(skip)]
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub first_name: String,
    pub last_name: String,
}
