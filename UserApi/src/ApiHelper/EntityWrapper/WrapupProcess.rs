/// Derives a JSON Schema for the annotated type using the `schemars` crate.
///
/// The `JsonSchema` trait allows types to be described in terms of JSON Schema,
/// which can be used for validation, documentation, and code generation purposes.
/// By deriving this trait, the type's structure will be automatically converted
/// into a corresponding JSON Schema representation.
///
/// # Example
/// ```
/// use schemars::JsonSchema;
///
/// #[derive(JsonSchema)]
/// struct MyStruct {
///     id: i32,
///     name: String,
/// }
/// ```
///
/// This will enable schema generation for `MyStruct`.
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
