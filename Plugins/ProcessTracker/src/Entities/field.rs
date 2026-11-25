use crate::Entities::form::Form;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::Value;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Field {
    #[serde(rename = "field_id")]
    pub field_id: Option<String>,
    #[serde(rename = "field_name")]
    pub field_name: String,
    #[serde(rename = "field_abbreviation")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_abbreviation: Option<String>,
    #[serde(rename = "field_label")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_label: Option<String>,
    #[serde(rename = "field_type")]
    pub field_type: String,
    #[serde(rename = "field_value")]
    pub field_value: Value,
    #[serde(rename = "field_order")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_order: Option<i32>,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "child_form_id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_child_form_id: Option<String>,
    #[serde(rename = "child_forms")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_child_forms: Option<Vec<Form>>,
    #[serde(rename = "enum_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_options: Option<Vec<EnumOption>>,
    #[serde(rename = "field_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_options: Option<Vec<FieldOption>>,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct EnumOption {
    #[serde(rename = "id")]
    pub id: Option<String>,
    #[serde(rename = "option")]
    pub option: String,
    #[serde(rename = "position")]
    pub position: Option<i32>,
    #[serde(rename = "active")]
    pub active: Option<bool>,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct OptionValues {
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<Vec<String>>,
    #[serde(rename = "inactive")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<Vec<String>>,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct FieldOption {
    #[serde(rename = "id")]
    pub id: Option<String>,
    #[serde(rename = "option")]
    pub option: String,
    #[serde(rename = "value")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<OptionValues>,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
}
