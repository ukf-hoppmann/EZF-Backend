/// Represents the wrap-up process for a patient, including process and form details.
///
/// # Fields
/// - `isNew`: Indicates whether this is a new process.
/// - `processValueId`: The unique identifier for the process value.
/// - `patientId`: The unique identifier for the patient.
/// - `processId`: The unique identifier for the process.
/// - `processForm`: The form associated with the process.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use Entities::Data::FormCore::Form;

#[derive(Debug, Default, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WrapupProcess {
    #[serde(rename = "is_new")]
    pub isNew: bool,
    #[serde(rename = "process_value_id")]
    pub processValueId: String,
    #[serde(rename = "patient_id")]
    pub patientId: String,
    #[serde(rename = "process_id")]
    pub processId: String,
    #[serde(rename = "process_form")]
    pub processForm: Form,
}
