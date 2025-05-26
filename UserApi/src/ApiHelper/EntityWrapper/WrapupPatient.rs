/// Derives JSON schema information for the annotated type, enabling automatic schema generation
/// for use in OpenAPI, Swagger, or other tools that consume JSON Schema definitions.
///
/// This trait is provided by the `schemars` crate and is commonly used to facilitate
/// API documentation and validation by describing the structure of types at compile time.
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
