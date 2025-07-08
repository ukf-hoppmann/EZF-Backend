/// Imports necessary modules and types for handling text value queries:
/// - `GetQueryExpression` from `DataAccess::SqlScripts` for building SQL query expressions.
/// - `TextValueResultData` from `InternalData::Scheme` for representing the result data structure of text values.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::TextValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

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
