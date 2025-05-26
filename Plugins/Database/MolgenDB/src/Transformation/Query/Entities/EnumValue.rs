/// This module imports necessary components for handling enum value queries.
///
/// - `GetQueryExpression` is used for constructing SQL query expressions.
/// - `EnumOptionResultData` provides the data structure for enum option results.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionResultData,
};
use serde_json::Value;
use welds::connections::mssql::MssqlClient;
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Infrastructure::Datasource::QueryType;

pub(crate) fn GetEnumValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    userId: &String,
    connector: &mut MssqlClient,
) -> Value {
    let expression = GetQueryExpression(&QueryType::QueryEnumOptionResultData.to_string()).unwrap();
    let enumOptionResult = fetchData::<EnumOptionResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId, userId],
        connector,
    );
    if let Ok(enumOptionVec) = enumOptionResult.as_ref() {
        if !enumOptionVec.is_empty() {
            if let Some(enumOption) = enumOptionVec.first() {
                return serde_json::Value::from(enumOption.option.clone());
            }
        }
    }

    serde_json::Value::Null
}
