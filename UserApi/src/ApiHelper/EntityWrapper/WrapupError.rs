use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WrapupError {
    #[serde(rename = "error")]
    pub userMessage: String,
    #[serde(rename = "detail")]
    pub detailedMessage: Option<String>,
}
