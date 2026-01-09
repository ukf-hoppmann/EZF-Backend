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
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::TextValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

#[cfg(feature = "analysis_db")]
pub(crate) async fn GetTextValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &mut Option<String>,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryTextValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<TextValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            *formValueId = Some(value.formValueId.clone());
            return Ok(serde_json::Value::from(value.value.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn GetTextValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryTextValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<TextValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            return Ok(serde_json::Value::from(value.value.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}
