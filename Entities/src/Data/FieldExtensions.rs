/// Represents extensions for a field, providing additional metadata and constraints.
///
/// `FieldExtensions` is a serializable, cloneable structure that holds optional
/// extended information about a field, such as unique field values.
///
/// # Fields
///
/// * `unique_field_values` - An optional vector of JSON [`Value`]s representing
///   the unique values that a field can contain. This field is skipped during
///   serialization if it is `None`.
///
/// # Implementations
///
/// * [`IDynamic`] - Enables dynamic casting to and from `Any`, allowing runtime
///   type reflection for `FieldExtensions`.
///
/// * [`IData`] - Provides data-related functionality, including:
///   - [`IData::get_type`] - Returns [`KindOfDataType::Fieldextension`] to identify
///     the type of data.
///   - [`IData::to_box`] - Boxes the current instance into a `Box<dyn IData>`.
///   - [`IData::to_json`] - Serializes the instance to a JSON string.
///
/// # Examples
///
/// ```rust
/// use crate::Entities::Data::FieldExtensions::FieldExtensions;
/// let extensions = FieldExtensions {
///     unique_field_values: Some(vec![
///         serde_json::json!("value1"),
///         serde_json::json!("value2"),
///     ]),
/// };
/// assert!(extensions.unique_field_values.is_some());
/// ```
use crate::Interfaces::{ IData::IData, KindOfDataType };
use Common::Interfaces::IDynamic::IDynamic;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Value };
use std::any::Any;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldExtensions {
    #[serde(rename = "unique_field_values")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unique_field_values: Option<Vec<Value>>,
}

impl IDynamic for FieldExtensions {
    fn as_any(&self) -> &dyn Any {
        self
    }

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
        serde_json::to_string(self)
    }
}
