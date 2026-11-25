use crate::Entities::field::Field;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::Value;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Form {
    #[serde(rename = "form_id")]
    pub form_id: Option<String>,
    #[serde(rename = "form_name")]
    pub form_name: String,
    #[serde(rename = "form_label")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_label: Option<String>,
    #[serde(rename = "parent_form_value_id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_form_value_id: Option<String>,
    #[serde(rename = "form_value_id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_form_value_id: Option<String>,
    #[serde(rename = "form_position")]
    pub form_position: i32,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "created_at")]
    pub initial_created_at: Option<Value>,
    #[serde(rename = "form_fields")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_fields: Option<Vec<Field>>,
}
