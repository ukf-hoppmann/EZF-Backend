/// Represents a field entity with various attributes describing its properties.
///
/// # Fields
/// - `field_id`: Optional unique identifier for the field.
/// - `field_name`: Name of the field.
/// - `field_abbreviation`: Optional abbreviation for the field name.
/// - `field_label`: Optional label for display purposes.
/// - `field_type`: Type of the field (e.g., string, integer, etc.).
/// - `field_mandatory`: Optional flag indicating if the field is mandatory.
/// - `field_value`: The value associated with the field, represented as a JSON value.
/// - `field_order`: Optional order index for sorting fields.
/// - `active`: Optional flag indicating if the field is active.
/// - `enum_values`: Optional list of possible values if the field is an enumeration.
///
/// This struct derives common traits for serialization, deserialization, schema generation,
/// and comparison.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Field {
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
    #[serde(rename = "field_mandatory")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_mandatory: Option<bool>,
    #[serde(rename = "field_value")]
    pub field_value: Value,
    #[serde(rename = "field_order")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_order: Option<i32>,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "enum_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_options: Option<Vec<EnumOption>>,
    #[serde(rename = "field_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_options: Option<Vec<FieldOption>>,
    #[serde(rename = "child_forms")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_forms: Option<Vec<crate::Data::FormCore::Form>>,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EnumOption {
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
pub struct FieldOption {
    #[serde(rename = "id")]
    pub id: Option<String>,
    #[serde(rename = "fieldId")]
    pub fieldId: Option<String>,
    #[serde(rename = "option")]
    pub option: String,
    #[serde(rename = "active")]
    pub active: Option<bool>,
}
