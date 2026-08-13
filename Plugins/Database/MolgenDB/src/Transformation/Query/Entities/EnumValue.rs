/// Retrieves the enum value as an ID for a given set of identifiers.
///
/// This function queries the database for an enum option result based on the provided
/// `fieldId`, `patientId`, `processValueId`, and `formId`. If a matching enum option is found,
/// it returns the `id` as a JSON value. If no match is found, it returns `serde_json::Value::Null`.
///
/// # Parameters
/// - `fieldId`: The identifier for the field.
/// - `patientId`: The identifier for the patient.
/// - `processValueId`: The identifier for the process value.
/// - `formId`: The identifier for the form.
/// - `formValueId`: (Only for `analysis_db` feature) A mutable reference to an optional string to store the form value ID.
/// - `connector`: A reference to the database client.
///
/// # Returns
/// - `Ok(Value)`: The ID of the enum option as a JSON value if found, otherwise `Null`.
/// - `Err(WeldsError)`: If an error occurs during the database operation.
///
/// # Feature Flags
/// - `analysis_db`: Includes `formValueId` parameter and updates it with the found form value ID.
/// - `no_analysis_db`: Omits the `formValueId` parameter.
///
/// # Errors
/// Returns an error if the database query fails.
///
/// # Example
/// ```ignore
/// let result = GetEnumValueAsId(&field_id, &patient_id, &process_value_id, &form_id, &mut form_value_id, connector).await?;
/// ```
use crate::{
    DataAccess::SqlAssets::get_query_expression,
    InternalData::Scheme::EnumOptionResultData,
};
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetEnumValueAsId(
    fieldId: &str,
    patientId: &str,
    processValueId: &str,
    formId: &str,
    formValueId: &mut Option<String>,
    connector: &dyn Client
) -> anyhow::Result<Value, WeldsError> {
    let expression = get_query_expression(QueryType::QueryEnumOptionResultData)?;
    let enumOptions = fetchDataAsync::<EnumOptionResultData>(
        &expression,
        &[
            &fieldId.to_string(),
            &patientId.to_string(),
            &processValueId.to_string(),
            &formId.to_string(),
        ],
        connector
    ).await?;
    if !enumOptions.is_empty() {
        let current_form_value_id = formValueId.as_deref();
        let foundFormValueId = enumOptions
            .into_iter()
            .find(|f| current_form_value_id == Some(f.formValueId.as_str()));
        if let Some(option) = foundFormValueId.as_ref() {
            *formValueId = Some(option.formValueId.clone());
            return Ok(serde_json::Value::from(option.id.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}
