use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::Value;

#[repr(C)]
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct FieldExtensions {
    #[serde(rename = "unique_field_values")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unique_field_values: Option<Vec<Value>>,
}
