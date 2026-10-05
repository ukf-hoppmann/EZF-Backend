/// A wrapper struct for patient data, used to encapsulate a `PatientCore` entity
/// along with a flag indicating whether the patient is new.
///
/// # Fields
/// - `isNew`: A boolean flag (serialized as `is_new`) that specifies if the patient is new.
/// - `patient`: The core patient data, represented by the `PatientCore` struct (serialized as `patient_core`).
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use UseCases::PatientManager::Domain::PatientCore::PatientCore;

#[derive(Debug, Default, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WrapupPatient {
    #[serde(rename = "is_new")]
    pub isNew: bool,
    #[serde(rename = "patient_core")]
    pub patient: PatientCore,
}
