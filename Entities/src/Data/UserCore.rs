/// Derives the `JsonSchema` trait for the annotated type, enabling automatic generation
/// of JSON Schema definitions for use in API documentation, validation, and code generation.
///
/// This trait is provided by the `schemars` crate and is commonly used to integrate with
/// tools such as OpenAPI generators or to validate JSON data structures at runtime.
///
/// # Example
/// ```rust
/// use schemars::JsonSchema;
/// #[derive(JsonSchema)]
/// struct MyStruct {
///     id: i32,
///     name: String,
/// }
/// ```
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };

#[repr(C)]
#[derive(Default, Debug, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct UserCore {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub first_name: String,
    pub last_name: String,
    pub api_key: Option<String>,
}
