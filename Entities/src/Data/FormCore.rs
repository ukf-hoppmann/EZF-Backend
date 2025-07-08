/// Imports the `IData` trait from the `Interfaces::IData` module and the `KindOfDataType` enum or struct from the `Interfaces` module.
/// These imports are used to define and work with data types and interfaces in the form data context.
use crate::Interfaces::{IData::IData, KindOfDataType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{error, Value};
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Form {
    pub form_id: String,
    pub form_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_label: Option<String>,
    pub form_position: i32,
    pub active: Option<bool>,
    pub form_fields: Option<Vec<Field>>,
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
    fn getType(&self) -> KindOfDataType {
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

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Field {
    #[serde(rename = "field_id")]
    pub field_id: String,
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
    #[serde(rename = "enum_values")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_values: Option<Vec<String>>,
}
