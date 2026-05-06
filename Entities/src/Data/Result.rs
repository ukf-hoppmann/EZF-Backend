/// Imports the `IData` trait from the `Interfaces::IData` module and the `KindOfDataType` enum or type from the `Interfaces` module.
/// These imports are used to provide data interface abstractions and data type categorization within this module.
use crate::Interfaces::{ IData::IData, KindOfDataType };
use serde::{ Deserialize, Serialize };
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
pub struct ResultData {
    #[serde(skip)]
    pub id: Uuid,
    pub result: String,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ResultData {}
unsafe impl Sync for ResultData {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for ResultData {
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
impl IData for ResultData {
    fn get_type(&self) -> KindOfDataType {
        KindOfDataType::ResultData
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}

impl ResultData {
    pub fn new(error: &str) -> Self {
        let mut this = ResultData::default();
        this.result = error.to_string();
        this
    }
}
