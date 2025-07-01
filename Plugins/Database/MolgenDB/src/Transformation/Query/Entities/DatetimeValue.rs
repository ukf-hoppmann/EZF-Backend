/// This module imports necessary components for handling datetime value queries.
///
/// - `GetQueryExpression` is imported from the `DataAccess::SqlScripts` module and is likely used to build or retrieve SQL query expressions.
/// - `DatetimeValueResultData` is imported from the `InternalData::Scheme` module and represents the result data structure for datetime values.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::DatetimeValueResultData,
};
use serde_json::Value;
use welds::Client;
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetDateValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> Value {
    let expression =
        GetQueryExpression(&QueryType::QueryDatetimeValueResultData.to_string()).unwrap();
    let valueResult = fetchDataAsync::<DatetimeValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await;
    if let Ok(valueVec) = valueResult.as_ref() {
        if !valueVec.is_empty() {
            if let Some(value) = valueVec.first() {
                if let Some(timestamp) = value.timestamp {
                    return serde_json::Value::from(timestamp.date().to_string());
                }
            }
        }
    }

    serde_json::Value::Null
}

pub(crate) async fn GetDatetimeValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> Value {
    let expression =
        GetQueryExpression(&QueryType::QueryDatetimeValueResultData.to_string()).unwrap();
    let valueResult = fetchDataAsync::<DatetimeValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await;
    if let Ok(valueVec) = valueResult.as_ref() {
        if !valueVec.is_empty() {
            if let Some(value) = valueVec.first() {
                if let Some(timestamp) = value.timestamp {
                    return serde_json::Value::from(timestamp.to_string());
                }
            }
        }
    }

    serde_json::Value::Null
}
