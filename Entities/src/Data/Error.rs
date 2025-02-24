use crate::Interfaces::{IData::IData, KindOfDataType};
use serde::{Deserialize, Serialize};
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
pub struct Error {
    #[serde(skip)]
    pub id: Uuid,
    pub error: String,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Error {}
unsafe impl Sync for Error {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for Error {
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
impl IData for Error {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::Error
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }
}

impl Error {
    pub fn new(error: &str) -> Self {
        let mut this = Error::default();
        this.error = error.to_string();
        this
    }
}
