use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use Entities::Data::FormCore::Form;

#[derive(Debug, Default, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WrapupRecursiveProcess {
    #[serde(rename = "is_new")]
    pub isNew: bool,
    #[serde(rename = "process_value_id")]
    pub processValueId: String,
    #[serde(rename = "patient_id")]
    pub patientId: String,
    #[serde(rename = "process_id")]
    pub processId: String,
    #[serde(rename = "child_form")]
    pub childForm: Form,
}
