/// Imports necessary modules and types for handling text value queries:
/// - `GetQueryExpression` from `DataAccess::SqlScripts` for building SQL query expressions.
/// - `TextValueResultData` from `InternalData::Scheme` for representing the result data structure of text values.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::TextValueResultData,
};
use serde_json::Value;
use welds::Client;
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetTextValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> Value {
    let expression = GetQueryExpression(&QueryType::QueryTextValueResultData.to_string()).unwrap();
    let valueResult = fetchDataAsync::<TextValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await;
    if let Ok(valueVec) = valueResult.as_ref() {
        if !valueVec.is_empty() {
            if let Some(value) = valueVec.first() {
                return serde_json::Value::from(value.value.clone());
            }
        }
    }

    serde_json::Value::Null
}
