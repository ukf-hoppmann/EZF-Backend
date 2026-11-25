use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct ProcessTrackerApiError {
    pub userMessage: String,
    pub detailedMessage: Option<String>,
}
