/// This module imports necessary components for handling enum value queries.
///
/// - `GetQueryExpression` is used for constructing SQL query expressions.
/// - `EnumOptionResultData` provides the data structure for enum option results.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionResultData,
};
use serde_json::Value;
use welds::Client;
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetEnumValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> Value {
    let expression = GetQueryExpression(&QueryType::QueryEnumOptionResultData.to_string()).unwrap();
    let enumOptionResult = fetchDataAsync::<EnumOptionResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await;
    if let Ok(enumOptionVec) = enumOptionResult.as_ref() {
        if !enumOptionVec.is_empty() {
            if let Some(enumOption) = enumOptionVec.first() {
                return serde_json::Value::from(enumOption.option.clone());
            }
        }
    }

    serde_json::Value::Null
}
