/// Represents the core data structure for a patient entity.
///
/// # Fields
///
/// * `id` - Optional unique identifier for the patient
/// * `first_name` - Patient's first name
/// * `last_name` - Patient's last name
/// * `primary_hospital_id` - Identifier of the patient's primary hospital
/// * `date_of_birth` - Patient's date of birth as a JSON value
/// * `sex` - Patient's biological sex
/// * `identifiers` - Optional list of additional identifiers (not deserialized from JSON)
///
/// # Traits
///
/// Implements `IDynamic` for dynamic type casting and `IData` for polymorphic data handling.
/// Supports serialization and deserialization via serde with JSON schema generation.
///
/// # Example
///
/// ```ignore
/// let patient = PatientCore {
///     id: Some("12345".to_string()),
///     first_name: "John".to_string(),
///     last_name: "Doe".to_string(),
///     primary_hospital_id: "HOSP001".to_string(),
///     date_of_birth: json!("1990-01-15"),
///     sex: Sex::Male,
///     identifiers: None,
/// };
/// ```
use crate::Interfaces::{ IData::IData, KindOfDataType };
use Common::Interfaces::IDynamic::IDynamic;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Value };
use std::any::Any;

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

impl IDynamic for PatientCore {
    fn as_any(&self) -> &dyn Any {
        self
    }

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
        serde_json::to_string(self)
    }
}
