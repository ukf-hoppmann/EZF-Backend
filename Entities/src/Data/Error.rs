/// Represents error information to be used in the system.
///
/// # Fields
/// - `id`: Unique identifier for the error (skipped during serialization).
/// - `userMessage`: Human-readable message describing the error.
/// - `detailedMessage`: Optional detailed message for debugging or logging purposes.
///
/// # Usage
/// This struct is intended to encapsulate error details that can be communicated to users or logged for diagnostics.
/// It implements traits for dynamic dispatch, serialization, and integration with the data interface system.
///
/// # Safety
/// `ErrorData` is marked as `Send` and `Sync` for safe usage across threads.
///
/// # Example
/// ```rust
/// let error = ErrorData::new("An error occurred", Some(&"Detailed error info".to_string()));
/// ```
use crate::Interfaces::{ IData::IData, KindOfDataType };
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::error;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

/*
    This struct is used to store the core information of a patient.
    It will be used to identy a patient and to store the basic information of a patient.
    Genetic data will be linked but stored in a different struct.
*/
#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ErrorData {
    pub userMessage: String,
    pub detailedMessage: Option<String>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ErrorData {}
unsafe impl Sync for ErrorData {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for ErrorData {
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
impl IData for ErrorData {
    fn get_type(&self) -> KindOfDataType {
        KindOfDataType::Error
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}

impl ErrorData {
    pub fn new(error: &str, detail: Option<&String>) -> Self {
        let mut this = ErrorData::default();
        this.userMessage = error.to_string();
        this.detailedMessage = detail.map(|d| d.to_string());
        this
    }
}
