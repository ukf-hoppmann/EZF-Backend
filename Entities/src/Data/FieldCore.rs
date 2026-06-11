/// Represents a single form field, including metadata, value, and optional nested content.
///
/// This type is designed for JSON serialization/deserialization and schema generation.
/// Most metadata fields are optional and skipped during serialization when `None`.
///
/// # Serde field mapping
/// - `field_id`
/// - `field_name`
/// - `field_abbreviation`
/// - `field_label`
/// - `field_type`
/// - `field_value`
/// - `field_order`
/// - `active`
/// - `enum_options`
/// - `field_options`
/// - `child_forms`
///
/// # Notes
/// - `field_value` uses `serde_json::Value` to support dynamic content.
/// - `enum_options` and `field_options` allow additional selectable/configurable behavior.
/// - `child_forms` enables hierarchical form composition.
///
/// Identifier of the field (if persisted).
///
/// Internal/programmatic field name.
///
/// Optional short alias or abbreviation.
///
/// Optional human-readable label.
///
/// Field type descriptor (for example, text, number, enum, etc.).
///
/// Whether this field is required.
///
/// Dynamic value payload for the field.
///
/// Optional position/order index among sibling fields.
///
/// Optional activation flag.
///
/// Optional list of selectable enum values.
///
/// Optional list of custom field options.
///
/// Optional nested child forms linked to this field.
///
/// Represents one selectable value in an enum-like field.
///
/// Optional identifier of the enum option.
///
/// Display/value text of the option.
///
/// Optional sort position.
///
/// Optional activation flag.
///
/// Represents a configurable option attached to a field.
///
/// Optional identifier of the field option.
///
/// Optional foreign key/reference to the owning field.
///
/// Option value/content.
///
/// Optional activation flag.
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::Value;
use crate::Data::FormCore::Form;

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
    #[serde(rename = "field_extensions")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_extensions: Option<FieldExtensions>,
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
pub struct OptionValues {
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<Vec<String>>,
    #[serde(rename = "inactive")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<Vec<String>>,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldOption {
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

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldExtensions {
    #[serde(rename = "unique_field_values")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unique_field_values: Option<Vec<Value>>,
}
