/// Represents a form entity with fields and metadata.
///
/// The `Form` struct encapsulates form configuration including identification,
/// naming, labeling, hierarchical relationships, and associated form fields.
///
/// # Fields
///
/// * `form_id` - Optional unique identifier for the form
/// * `form_name` - Required name of the form
/// * `form_label` - Optional human-readable label for the form
/// * `parent_form_value_id` - Optional identifier linking to a parent form value
/// * `child_form_value_id` - Optional identifier for child form values
/// * `form_position` - Positional ordering of the form (required)
/// * `active` - Optional boolean flag indicating if the form is active
/// * `initial_created_at` - Optional timestamp of form creation
/// * `form_fields` - Optional collection of fields contained within the form
///
/// # Serialization
///
/// The struct supports JSON serialization and deserialization with custom field
/// name mappings via serde attributes. Optional fields are excluded from
/// serialization when `None`.
///
/// # Traits
///
/// Implements `IDynamic` for runtime type reflection and `IData` for consistent
/// data handling across the application, including type identification, boxing,
/// and JSON conversion.
use crate::{ Data::FieldCore::Field, Interfaces::{ IData::IData, KindOfDataType } };
use Common::Interfaces::IDynamic::IDynamic;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Value };
use std::any::Any;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Form {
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

impl IDynamic for Form {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[typetag::serde]
impl IData for Form {
    fn get_type(&self) -> KindOfDataType {
        KindOfDataType::Form
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        serde_json::to_string(self)
    }
}
