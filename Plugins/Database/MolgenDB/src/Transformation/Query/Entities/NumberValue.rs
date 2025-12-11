/// Retrieves an integer value from the database for the specified field, patient, process value, and form.
///
/// # Arguments
///
/// * `fieldId` - The ID of the field to query.
/// * `patientId` - The ID of the patient to query.
/// * `processValueId` - The ID of the process value to query.
/// * `formId` - The ID of the form to query.
/// * `connector` - The database client used for the query.
///
/// # Returns
///
/// Returns a `serde_json::Value` containing the integer value if found, or `serde_json::Value::Null` if not found.
///
/// # Errors
///
/// Returns an error if the query fails or the data cannot be retrieved.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::NumberValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetIntValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(value) = value.value {
                return Ok(serde_json::Value::from(value as i64));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

pub(crate) async fn GetFloatValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(value) = value.value {
                return Ok(serde_json::Value::from(value));
            }
        }
    }

    Ok(serde_json::Value::Null)
}
