/// Retrieves the text value associated with the specified identifiers from the database.
///
/// # Parameters
/// - `fieldId`: The ID of the field to query.
/// - `patientId`: The ID of the patient.
/// - `processValueId`: The ID of the process value.
/// - `formId`: The ID of the form.
/// - `formValueId`: (Only for `analyse_db` feature) A mutable reference to an `Option<String>` where the form value ID will be stored if found.
/// - `connector`: A reference to the database client.
///
/// # Returns
/// Returns a `Result` containing the text value as a `serde_json::Value` if found, or `serde_json::Value::Null` if not found. Returns a `WeldsError` on failure.
///
/// # Features
/// - When the `analyse_db` feature is enabled, the function also updates `formValueId` with the found value's form value ID.
/// - When the `noanalyse_db` feature is enabled, the function does not update `formValueId`.
///
/// # Errors
/// Returns an error if the database query fails or if the query expression cannot be retrieved.
///
/// # Example
/// ```ignore
/// let mut form_value_id = None;
/// let result = GetTextValue(
///     &field_id,
///     &patient_id,
///     &process_value_id,
///     &form_id,
///     &mut form_value_id,
///     connector,
/// ).await?;
/// ```
use crate::{
    DataAccess::SqlAssets::get_query_expression,
    InternalData::Scheme::TextValueResultData,
};
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetTextValue(
    fieldId: &str,
    patientId: &str,
    processValueId: &str,
    formId: &str,
    formValueId: &mut Option<String>,
    connector: &dyn Client
) -> anyhow::Result<Value, WeldsError> {
    let expression = get_query_expression(QueryType::QueryTextValueResultData)?;
    let valueVec = fetchDataAsync::<TextValueResultData>(
        &expression,
        &[
            &fieldId.to_string(),
            &patientId.to_string(),
            &processValueId.to_string(),
            &formId.to_string(),
        ],
        connector
    ).await?;
    if !valueVec.is_empty() {
        let current_form_value_id = formValueId.as_deref();
        let foundFormValueId = valueVec
            .into_iter()
            .find(|f| current_form_value_id == Some(f.formValueId.as_str()));
        if let Some(value) = foundFormValueId.as_ref() {
            *formValueId = Some(value.formValueId.clone());
            return Ok(serde_json::Value::from(value.value.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}
