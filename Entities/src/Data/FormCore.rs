/// Represents a form entity containing metadata and associated fields.
///
/// # Fields
/// - `form_id`: Optional unique identifier for the form.
/// - `form_name`: Name of the form.
/// - `form_label`: Optional label for the form, used for display purposes.
/// - `form_position`: Position or order of the form.
/// - `active`: Optional flag indicating if the form is active.
/// - `form_fields`: Optional list of fields associated with the form.
///
/// # Traits
/// Implements `Send`, `Sync`, `IDynamic`, and `IData` for dynamic dispatch, serialization, and thread safety.
///
/// # Serialization
/// Supports serialization and deserialization via Serde and JSON schema generation via Schemars.
use crate::{ Data::FieldCore::Field, Interfaces::{ IData::IData, KindOfDataType } };
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Value };
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Form {
    #[serde(rename = "form_id")]
    pub form_id: Option<String>,
    #[serde(rename = "form_name")]
    pub form_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "form_label")]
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
    #[serde(rename = "form_fields")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_fields: Option<Vec<Field>>,
    #[serde(rename = "initial_created_at")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_created_at: Option<Value>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Form {}
unsafe impl Sync for Form {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for Form {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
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
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}
