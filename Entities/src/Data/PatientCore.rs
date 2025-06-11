/// Imports the `IData` trait from the `Interfaces::IData` module and the `KindOfDataType` enum or struct
/// from the `Interfaces` module. These imports are used for handling data interfaces and specifying
/// the kind of data type within the patient core data context.
use crate::Interfaces::{IData::IData, KindOfDataType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{error, Value};
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub enum Sex {
    #[default]
    #[serde(rename = "u")]
    Unknown = 0x0,
    #[serde(rename = "m")]
    Male = 0x1,
    #[serde(rename = "f")]
    Female = 0x2,
}

#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Identifier {
    #[serde(rename = "type")]
    pub identifierType: String,
    #[serde(rename = "value")]
    pub value: Option<String>,
}

/*
    This struct is used to store the core information of a patient.
    It will be used to identy a patient and to store the basic information of a patient.
    Genetic data will be linked but stored in a different struct.
*/
#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PatientCore {
    pub id: Option<String>,
    pub first_name: String,
    pub last_name: String,
    pub primary_hospital_id: String,
    pub birth_date: Value,
    pub sex: Sex,
    #[serde(skip_deserializing)]
    pub identifiers: Vec<Identifier>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for PatientCore {}
unsafe impl Sync for PatientCore {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for PatientCore {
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
impl IData for PatientCore {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::PatientCore
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}
