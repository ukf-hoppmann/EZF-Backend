/// Represents a process entity with associated metadata and forms.
///
/// # Fields
/// - `process_id`: Optional unique identifier for the process.
/// - `process_name`: Name of the process.
/// - `process_value_id`: Optional value identifier associated with the process.
/// - `current_step`: Optional current step index of the process.
/// - `created_at`: Timestamp or value indicating when the process was created.
/// - `active`: Optional flag indicating if the process is active.
/// - `forms`: Optional list of forms associated with the process.
///
/// # Traits
/// - Implements `Send` and `Sync` for thread safety.
/// - Implements `IDynamic` for dynamic type casting.
/// - Implements `IData` for data type identification, boxing, and JSON serialization.
///
/// # Serialization
/// - Supports serialization and deserialization via Serde.
/// - Supports JSON schema generation via Schemars.
///
/// # Example
/// ```rust
/// let process = Process {
///     process_id: Some("123".to_string()),
///     process_name: "Example Process".to_string(),
///     process_value_id: None,
///     current_step: Some(1),
///     created_at: serde_json::json!("2024-06-01T12:00:00Z"),
///     active: Some(true),
///     forms: None,
/// };
/// ```
use crate::{ Data::FormCore::Form, Interfaces::{ IData::IData, KindOfDataType } };
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Value };
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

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
    #[serde(rename = "created_at")]
    pub created_at: Value,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "forms")]
    pub forms: Option<Vec<Form>>,
    #[serde(rename = "initial_created_at")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_created_at: Option<Value>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Process {}
unsafe impl Sync for Process {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for Process {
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
impl IData for Process {
    fn get_type(&self) -> KindOfDataType {
        KindOfDataType::Process
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}
