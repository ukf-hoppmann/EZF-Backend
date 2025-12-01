/// Represents a form entity containing metadata and associated fields.
///
/// # Fields
/// - `form_id`: Optional unique identifier for the form.
/// - `form_name`: Name of the form.
/// - `form_label`: Optional label for the form, used for display purposes.
/// - `form_position`: Position or order of the form.
/// - `active`: Optional flag indicating if the form is active.
/// - `form_fields`: Optional list of fields associated with the form.
///
/// # Traits
/// Implements `Send`, `Sync`, `IDynamic`, and `IData` for dynamic dispatch, serialization, and thread safety.
///
/// # Serialization
/// Supports serialization and deserialization via Serde and JSON schema generation via Schemars.
use crate::Data::Error::ErrorData;
use crate::Data::PatientCore::PatientCore;
use crate::Interfaces::{IData::IData, KindOfDataType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::error;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PersistPatientData {
    pub patient: Option<PatientCore>,
    pub error: Option<ErrorData>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for PersistPatientData {}
unsafe impl Sync for PersistPatientData {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for PersistPatientData {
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
impl IData for PersistPatientData {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::PersistPatient
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}
