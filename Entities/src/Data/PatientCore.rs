/// Imports the `IData` trait from the `Interfaces::IData` module and the `KindOfDataType` enum or struct
/// from the `Interfaces` module. These imports are used for handling data interfaces and specifying
/// the type of data within the `PatientCore` module.
use crate::Interfaces::{ IData::IData, KindOfDataType };
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Value };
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
#[derive(Default, Debug, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Identifier {
    #[serde(rename = "type")]
    pub identifierType: String,
    #[serde(rename = "value")]
    pub value: Option<String>,
}

#[repr(C)]
#[derive(Default, Debug, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PatientCore {
    pub id: Option<String>,
    pub first_name: String,
    pub last_name: String,
    pub primary_hospital_id: String,
    pub date_of_birth: Value,
    pub sex: Sex,
    #[serde(skip_deserializing)]
    pub identifiers: Option<Vec<Identifier>>,
}

unsafe impl Send for PatientCore {}
unsafe impl Sync for PatientCore {}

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
    fn get_type(&self) -> KindOfDataType {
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
