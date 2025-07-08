/// This module imports necessary components for handling Boolean value queries.
///
/// - `GetQueryExpression` is imported from the `DataAccess::SqlScripts` module and is likely used to construct or retrieve SQL query expressions.
/// - `BooleanValueResultData` is imported from the `InternalData::Scheme` module and represents the result data structure for Boolean values.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::BooleanValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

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
