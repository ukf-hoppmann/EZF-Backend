use std::fmt;

use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };

/// API-layer error payload used for legacy-compatible JSON responses.
///
/// This type intentionally remains owned by `UserApi`; it is no longer a shared
/// backend/domain entity. The serialized field names preserve the existing HTTP contract.
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ApiError {
    #[serde(rename = "userMessage")]
    pub userMessage: String,
    #[serde(rename = "detailedMessage")]
    pub detailedMessage: Option<String>,
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.userMessage, self.detailedMessage.as_deref().unwrap_or(""))
    }
}

impl ApiError {
    #[must_use]
    pub fn new(error: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            userMessage: error.into(),
            detailedMessage: detail,
        }
    }
}
