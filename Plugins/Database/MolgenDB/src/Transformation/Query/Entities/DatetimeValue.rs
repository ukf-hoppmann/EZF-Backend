/// Retrieves the date part of a datetime value for a specific field, patient, process value, and form.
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
/// Returns a `serde_json::Value` containing the date as a string if found, or `Null` if not found.
///
/// # Errors
///
/// Returns an error if the query fails or if there is a problem fetching the data.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::DatetimeValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetDateValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryDatetimeValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<DatetimeValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(timestamp) = value.timestamp {
                return Ok(serde_json::Value::from(timestamp.date().to_string()));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

pub(crate) async fn GetDatetimeValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryDatetimeValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<DatetimeValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(timestamp) = value.timestamp {
                return Ok(serde_json::Value::from(timestamp.to_string()));
            }
        }
    }

    Ok(serde_json::Value::Null)
}
