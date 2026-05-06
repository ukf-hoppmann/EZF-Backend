/// Represents a view of data grouped by process, containing patients and their associated forms and fields.
///
/// # Fields
/// - `patientsByProcess`: A vector of `ViewByPatient` structs, each representing a patient and their forms/fields.
///
/// # Traits
/// - Implements `Send` and `Sync` for thread safety.
/// - Implements `IDynamic` for dynamic type casting.
/// - Implements `IData` for data type identification, boxing, and JSON serialization.
use crate::Data::FieldCore::Field;
use crate::Data::PatientCore::PatientCore;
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
    #[serde(rename = "patientsByProcess")]
    pub patientsByProcess: Vec<ViewByPatient>,
}

#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ViewByPatient {
    #[serde(rename = "patient")]
    pub patient: PatientCore,
    #[serde(rename = "fieldsByForms")]
    pub fieldsByForms: Vec<ViewByForm>,
}

#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ViewByForm {
    #[serde(rename = "form_id")]
    pub form_id: String,
    #[serde(rename = "fields")]
    pub fields: Vec<Field>,
}

// #[repr(C)]
// #[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
// #[serde(rename_all = "camelCase")]
// pub struct ViewByProcess {
//     #[serde(rename = "patientsByProcess")]
//     pub patientsByProcess: Vec<PatientCore>,
//     #[serde(rename = "fieldsByProcess")]
//     pub fieldsByProcess: Vec<FieldsByProcess>,
// }
// #[repr(C)]
// #[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
// #[serde(rename_all = "camelCase")]
// pub struct FieldsByProcess {
//     #[serde(rename = "form_id")]
//     pub form_id: String,
//     #[serde(rename = "fields")]
//     pub fields: Vec<(String, Vec<Field>)>,
// }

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
    fn get_type(&self) -> KindOfDataType {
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
