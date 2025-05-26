/// This module imports necessary components for handling number value entities in queries.
///
/// - `GetQueryExpression` is used for constructing SQL query expressions.
/// - `NumberValueResultData` defines the data structure for number value results.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::NumberValueResultData,
};
use serde_json::Value;
use welds::connections::mssql::MssqlClient;
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Infrastructure::Datasource::QueryType;

pub(crate) fn GetIntValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    userId: &String,
    connector: &mut MssqlClient,
) -> Value {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueResult = fetchData::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId, userId],
        connector,
    );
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

pub(crate) fn GetFloatValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    userId: &String,
    connector: &mut MssqlClient,
) -> Value {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueResult = fetchData::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId, userId],
        connector,
    );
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
