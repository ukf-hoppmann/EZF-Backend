/// Represents a view of a process, including its associated patient and forms.
///
/// # Fields
/// - `process`: The process associated with this view.
/// - `patient`: The patient core data associated with the process.
/// - `forms`: A list of forms related to the process and patient.
///
/// # Traits
/// - Implements `Send` and `Sync` for thread safety.
/// - Implements `IDynamic` for dynamic type casting.
/// - Implements `IData` for data type identification, boxing, and JSON serialization.
///
/// # Serialization
/// - Uses camelCase for field names in serialization.
/// - Supports serialization and deserialization via Serde.
/// - Supports JSON schema generation via Schemars.
///
/// # Usage
/// Used as part of a collection (`ViewRoot`) to represent multiple process views.
use crate::Data::FormCore::Form;
use crate::Data::PatientCore::PatientCore;
use crate::Data::ProcessCore::Process;
use crate::Interfaces::IData::IData;
use crate::Interfaces::KindOfDataType;
use schemars::JsonSchema;
use serde_derive::Deserialize;
use serde_derive::Serialize;
use serde_json::error;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ViewByProcess {
    #[serde(rename = "process")]
    pub process: Process,
    #[serde(rename = "patient")]
    pub patient: PatientCore,
    #[serde(rename = "forms")]
    pub forms: Vec<Form>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ViewByProcess {}
unsafe impl Sync for ViewByProcess {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for ViewByProcess {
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
impl IData for ViewByProcess {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::ViewByProcess
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}
