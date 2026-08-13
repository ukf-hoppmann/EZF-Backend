/// # ViewByProcess
/// Represents a view of data organized by process, containing a list of patients and their associated data.
///
/// ## Fields
/// - `patientsByProcess`: A list of [`ViewByPatient`] entries, each representing a patient and their associated form data.
///
/// ## Traits
/// - Implements [`IDynamic`] for dynamic dispatch support.
/// - Implements [`IData`] for data management, providing methods to get the data type, convert to a boxed trait object, and serialize to JSON.
///
/// # ViewByPatient
/// Represents a view of data organized by patient, containing a patient and their associated form data.
///
/// ## Fields
/// - `patient`: A [`PatientCore`] entry representing the patient.
/// - `fieldsByForms`: A list of [`ViewByForm`] entries, each representing a form and its associated fields.
///
/// # ViewByForm
/// Represents a view of data organized by form, containing a form ID and its associated fields.
///
/// ## Fields
/// - `form_id`: A [`String`] representing the form ID.
/// - `fields`: A list of [`Field`] entries, each representing a field in the form.
use crate::Data::FieldCore::Field;
use crate::Data::PatientCore::PatientCore;
use crate::Interfaces::{ IData::IData, KindOfDataType };
use Common::Interfaces::IDynamic::IDynamic;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::error;
use std::any::Any;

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

impl IDynamic for ViewByProcess {
    fn as_any(&self) -> &dyn Any {
        self
    }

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
        serde_json::to_string(self)
    }
}
