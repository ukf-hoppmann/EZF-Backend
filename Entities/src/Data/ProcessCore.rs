/// Represents a process entity in the EZF backend system.
///
/// A `Process` is a core data structure that holds information about a specific
/// process, including its identifier, name, current step, and associated forms.
///
/// # Fields
///
/// * `process_id` - An optional unique identifier for the process.
/// * `process_name` - The name of the process.
/// * `process_value_id` - An optional identifier linking the process to a specific value.
/// * `current_step` - An optional integer representing the current step in the process.
/// * `active` - An optional boolean indicating whether the process is currently active.
///   This field is skipped during serialization if `None`.
/// * `initial_created_at` - An optional timestamp representing when the process was initially created.
/// * `forms` - An optional list of [`Form`] entities associated with the process.
///
/// # Traits
///
/// * [`IDynamic`] - Allows dynamic casting of the `Process` struct.
/// * [`IData`] - Provides data type information and serialization utilities.
///
/// # Examples
///
/// ```rust
/// use crate::Entities::Data::ProcessCore::Process;
/// let process = Process {
///     process_id: Some("123".to_string()),
///     process_name: "My Process".to_string(),
///     process_value_id: None,
///     current_step: Some(1),
///     active: Some(true),
///     initial_created_at: None,
///     forms: None,
/// };
/// ```
use crate::{ Data::FormCore::Form, Interfaces::{ IData::IData, KindOfDataType } };
use Common::Interfaces::IDynamic::IDynamic;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Value };
use std::any::Any;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Process {
    #[serde(rename = "process_id")]
    pub process_id: Option<String>,
    #[serde(rename = "process_name")]
    pub process_name: String,
    #[serde(rename = "process_value_id")]
    pub process_value_id: Option<String>,
    #[serde(rename = "current_step")]
    pub current_step: Option<i32>,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "created_at")]
    pub initial_created_at: Option<Value>,
    #[serde(rename = "forms")]
    pub forms: Option<Vec<Form>>,
}

impl IDynamic for Process {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[typetag::serde]
impl IData for Process {
    fn get_type(&self) -> KindOfDataType {
        KindOfDataType::Process
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        serde_json::to_string(self)
    }
}
