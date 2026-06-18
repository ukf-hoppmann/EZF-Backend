/// Represents field extensions with optional unique field values.
///
/// `FieldExtensions` is a data structure used to store metadata about field extensions,
/// particularly unique values associated with a field. It implements serialization,
/// deserialization, and various trait interfaces for dynamic behavior and data handling.
///
/// # Fields
///
/// * `unique_field_values` - An optional vector of JSON values representing the unique
///   values that can be associated with this field extension.
///
/// # Thread Safety
///
/// This struct implements `Send` and `Sync` traits, making it safe to share across
/// thread boundaries.
///
/// # Traits
///
/// - Implements `IDynamic` for dynamic type casting via `Any`
/// - Implements `IData` for JSON serialization and type identification
/// - Implements standard derives: `Debug`, `Default`, `Clone`, `Hash`, `Eq`, `PartialEq`
/// - Supports JSON serialization/deserialization via `serde` and `schemars`
///
/// # Example
///
/// ```ignore
/// let extensions = FieldExtensions {
///     unique_field_values: Some(vec![Value::String("value1".to_string())]),
/// };
/// let json = extensions.to_json().unwrap();
/// ```
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::{ Value, error };
use crate::Interfaces::{ IData::IData, KindOfDataType };

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldExtensions {
    #[serde(rename = "unique_field_values")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unique_field_values: Option<Vec<Value>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for FieldExtensions {}
unsafe impl Sync for FieldExtensions {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for FieldExtensions {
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
impl IData for FieldExtensions {
    fn get_type(&self) -> KindOfDataType {
        KindOfDataType::Fieldextension
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}
