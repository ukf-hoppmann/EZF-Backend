/// Retrieves the enum value associated with the given identifiers from the database.
///
/// This function executes a query to fetch `EnumOptionResultData` based on the provided
/// `fieldId`, `patientId`, `processValueId`, and `formId`. If a matching option is found,
/// it returns the `id` of the first result as a JSON value. If no result is found, it returns `Null`.
///
/// # Parameters
/// - `fieldId`: The identifier of the field to query.
/// - `patientId`: The identifier of the patient.
/// - `processValueId`: The identifier of the process value.
/// - `formId`: The identifier of the form.
/// - `formValueId`: (Only for `analyse_db` feature) A mutable reference to an optional form value ID, which will be set if a result is found.
/// - `connector`: A reference to the database client.
///
/// # Returns
/// Returns a `Result` containing the enum value as a `serde_json::Value` if found, or `Null` if not found.
/// Returns a `WeldsError` if the query fails.
///
/// # Feature Flags
/// - `analyse_db`: Updates `formValueId` with the found value's form ID.
/// - `noanalyse_db`: Does not update `formValueId`.
///
/// # Errors
/// Returns an error if the query execution fails.
///
/// # Example
/// ```ignore
/// let value = GetEnumValue(&field_id, &patient_id, &process_value_id, &form_id, &mut form_value_id, connector).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

#[cfg(feature = "analysis_db")]
pub(crate) async fn GetEnumValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &mut Option<String>,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryEnumOptionResultData.to_string()).unwrap();
    let options = fetchDataAsync::<EnumOptionResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !options.is_empty() {
        if let Some(option) = options.first() {
            *formValueId = Some(option.formValueId.clone());
            return Ok(serde_json::Value::from(option.id.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn GetEnumValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryEnumOptionResultData.to_string()).unwrap();
    let options = fetchDataAsync::<EnumOptionResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !options.is_empty() {
        if let Some(option) = options.first() {
            return Ok(serde_json::Value::from(option.id.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}
