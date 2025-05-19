use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use Entities::Data::PatientCore::PatientCore;

#[derive(Debug, Default, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WrapupPatient {
    #[serde(rename = "is_new")]
    pub isNew: bool,
    #[serde(rename = "patient_core")]
    pub patient: PatientCore,
}
