/// This module imports necessary components for handling datetime value queries.
///
/// - `GetQueryExpression` is imported from the `DataAccess::SqlScripts` module and is likely used to build or retrieve SQL query expressions.
/// - `DatetimeValueResultData` is imported from the `InternalData::Scheme` module and represents the result data structure for datetime values.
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
