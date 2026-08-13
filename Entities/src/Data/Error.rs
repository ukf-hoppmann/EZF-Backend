/// Represents error data with a user-facing message and an optional detailed message.
///
/// # Fields
///
/// * `userMessage` - A human-readable error message intended for the end user.
/// * `detailedMessage` - An optional detailed error message providing additional context.
///
/// # Examples
///
/// ```rust
/// use crate::Entities::Data::Error::ErrorData;
/// let error = ErrorData::new("An error occurred", Some(&"Detailed error message".to_string()));
/// assert_eq!(error.userMessage, "An error occurred");
/// assert_eq!(error.detailedMessage, Some("Detailed error message".to_string()));
/// ```
///
/// # Implements
///
/// * [`IDynamic`] - Allows dynamic casting of the struct.
/// * [`IData`] - Provides data type information and serialization.
///
/// # Notes
///
/// * The struct is marked with `#[repr(C)]` for C compatibility.
/// * The `get_type` method returns [`KindOfDataType::Error`].
use crate::Interfaces::{ IData::IData, KindOfDataType };
use Common::Interfaces::IDynamic::IDynamic;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::error;
use std::any::Any;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ErrorData {
    pub userMessage: String,
    pub detailedMessage: Option<String>,
}

impl IDynamic for ErrorData {
    fn as_any(&self) -> &dyn Any {
        self
    }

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
        serde_json::to_string(self)
    }
}

impl ErrorData {
    #[must_use]
    pub fn new(error: &str, detail: Option<&String>) -> Self {
        Self {
            userMessage: error.to_owned(),
            detailedMessage: detail.cloned(),
        }
    }
}
