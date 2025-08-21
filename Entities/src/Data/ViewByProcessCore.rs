/// Represents a view of data grouped by process, containing the associated process and a list of patients with their respective form fields.
///
/// # Fields
/// - `process`: The process associated with this view.
/// - `patientsByProcess`: A vector of `ViewByPatient` structs, each representing a patient and their fields grouped by form.
use crate::Data::FieldCore::Field;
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
    #[serde(rename = "patientsByProcess")]
    pub patientsByProcess: Vec<ViewByPatient>,
}

#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ViewByPatient {
    #[serde(rename = "patient")]
    pub patient: PatientCore,
    #[serde(rename = "fieldsByForm")]
    pub fieldsByForms: Vec<Vec<Field>>,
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
