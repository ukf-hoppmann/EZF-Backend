/// Retrieves a boolean value associated with the specified field, patient, process, and form identifiers.
///
/// # Parameters
/// - `fieldId`: The identifier of the field to query.
/// - `patientId`: The identifier of the patient.
/// - `processValueId`: The identifier of the process value.
/// - `formId`: The identifier of the form.
/// - `formValueId`: (Only with `analyse_db` feature) A mutable reference to an `Option<String>` that will be set to the form value ID if found.
/// - `connector`: A reference to the database client implementing the `Client` trait.
///
/// # Returns
/// Returns a `Result` containing the boolean value as a `serde_json::Value` if found, or `serde_json::Value::Null` if not found.
///
/// # Errors
/// Returns an error if the query expression cannot be retrieved or if the database query fails.
///
/// # Feature Flags
/// - With the `analyse_db` feature enabled, the function also sets the `formValueId` if a value is found.
/// - With the `noanalyse_db` feature, the function does not modify `formValueId`.
///
/// # Example
/// ```ignore
/// let mut form_value_id = None;
/// let result = GetBoolValue(&field_id, &patient_id, &process_value_id, &form_id, &mut form_value_id, connector).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::BooleanValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

#[cfg(feature = "analysis_db")]
pub(crate) async fn GetBoolValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &mut Option<String>,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryBooleanValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<BooleanValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            *formValueId = Some(value.formValueId.clone());
            if let Some(val) = value.value {
                return Ok(serde_json::Value::from(val));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn GetBoolValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryBooleanValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<BooleanValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(val) = value.value {
                return Ok(serde_json::Value::from(val));
            }
        }
    }

    Ok(serde_json::Value::Null)
}
