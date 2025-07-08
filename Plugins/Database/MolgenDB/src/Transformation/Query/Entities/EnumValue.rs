/// This module imports necessary components for handling enum value queries.
///
/// - `GetQueryExpression` is used for constructing SQL query expressions.
/// - `EnumOptionResultData` provides the data structure for enum option results.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetEnumValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryEnumOptionResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<EnumOptionResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(enumOption) = valueVec.first() {
            return Ok(serde_json::Value::from(enumOption.option.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}
