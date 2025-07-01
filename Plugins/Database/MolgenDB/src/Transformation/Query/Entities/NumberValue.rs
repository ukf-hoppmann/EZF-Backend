/// This module imports necessary components for handling number value entities in queries.
///
/// - `GetQueryExpression` is used for constructing SQL query expressions.
/// - `NumberValueResultData` defines the data structure for number value results.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::NumberValueResultData,
};
use serde_json::Value;
use welds::Client;
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetIntValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> Value {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueResult = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await;
    if let Ok(valueVec) = valueResult.as_ref() {
        if !valueVec.is_empty() {
            if let Some(value) = valueVec.first() {
                if let Some(value) = value.value {
                    return serde_json::Value::from(value as i64);
                }
            }
        }
    }

    serde_json::Value::Null
}

pub(crate) async fn GetFloatValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> Value {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueResult = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await;
    if let Ok(valueVec) = valueResult.as_ref() {
        if !valueVec.is_empty() {
            if let Some(value) = valueVec.first() {
                if let Some(value) = value.value {
                    return serde_json::Value::from(value);
                }
            }
        }
    }

    serde_json::Value::Null
}
