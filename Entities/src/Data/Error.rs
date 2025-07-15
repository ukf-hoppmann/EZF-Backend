/// Imports the `IData` trait from the `Interfaces::IData` module and the `KindOfDataType` enum or type from the `Interfaces` module.
/// These imports are likely used for defining or handling data-related errors in this module.
use crate::Interfaces::{IData::IData, KindOfDataType};
use serde::{Deserialize, Serialize};
use serde_json::error;
use std::any::Any;
use uuid::Uuid;
use Common::Interfaces::IDynamic::IDynamic;

/*
    This struct is used to store the core information of a patient.
    It will be used to identy a patient and to store the basic information of a patient.
    Genetic data will be linked but stored in a different struct.
*/
#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct ErrorData {
    #[serde(skip)]
    pub id: Uuid,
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
    fn getType(&self) -> KindOfDataType {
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
