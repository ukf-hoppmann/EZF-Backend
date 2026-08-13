/// Represents a form field and its associated metadata, value, and optional child structures.
///
/// This model is intended for serialization/deserialization across API boundaries and supports:
/// - basic field identity (`field_id`, `field_name`)
/// - display/customization metadata (`field_abbreviation`, `field_label`, `field_order`)
/// - runtime semantics (`field_type`, `field_value`, `active`)
/// - hierarchical composition (`field_child_form_id`, `field_child_forms`)
/// - selectable configuration (`enum_options`, `field_options`)
///
/// ## Notes
/// - Most optional members are omitted from serialized output when `None`.
/// - `field_value` is `serde_json::Value` to allow polymorphic values.
/// - `field_type` should describe how `field_value` is interpreted by consumers.
///
/// # Fields
/// - `field_id`: Optional unique identifier for the field.
/// - `field_name`: Internal or canonical field name.
/// - `field_abbreviation`: Optional short name/code for compact display.
/// - `field_label`: Optional human-readable label.
/// - `field_type`: Field data type discriminator (e.g., text, number, enum).
/// - `field_value`: Raw value payload for the field.
/// - `field_order`: Optional ordering index for display or processing.
/// - `active`: Optional activation flag.
/// - `field_child_form_id`: Optional identifier of a linked child form.
/// - `field_child_forms`: Optional embedded child form definitions.
/// - `enum_options`: Optional list of enum-like selectable values.
/// - `field_options`: Optional list of conditional or advanced field options.

/// Represents a selectable enum-style option for a field.
///
/// # Fields
/// - `id`: Optional unique identifier for the option.
/// - `option`: Display or stored option text/value.
/// - `position`: Optional ordering index among sibling options.
/// - `active`: Optional activation flag for this option.

/// Represents conditional value groups used by a `FieldOption`.
///
/// The two groups typically model states (e.g., enabled/disabled paths),
/// where each list contains values relevant to that state.
///
/// # Fields
/// - `on`: Optional list of values considered active/applicable.
/// - `off`: Optional list of values considered inactive/non-applicable.

/// Represents an advanced or conditional option attached to a field.
///
/// # Fields
/// - `id`: Optional unique identifier for the field option.
/// - `option`: Name/key of the option.
/// - `value`: Optional structured values for active/inactive conditions.
/// - `active`: Optional activation flag for this field option.
use crate::Data::FormCore::Form;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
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
