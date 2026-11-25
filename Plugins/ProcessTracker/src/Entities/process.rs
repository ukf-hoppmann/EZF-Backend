use crate::Entities::form::Form;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::Value;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Process {
    #[serde(rename = "process_id")]
    pub process_id: Option<String>,
    #[serde(rename = "process_name")]
    pub process_name: String,
    #[serde(rename = "process_value_id")]
    pub process_value_id: Option<String>,
    #[serde(rename = "current_step")]
    pub current_step: Option<i32>,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "created_at")]
    pub initial_created_at: Option<Value>,
    #[serde(rename = "forms")]
    pub forms: Option<Vec<Form>>,
}
