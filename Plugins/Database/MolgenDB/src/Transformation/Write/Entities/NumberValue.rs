/// Imports the `GetWriteExpression` trait or function from the `SqlScripts` module,
/// which is part of the `DataAccess` submodule in the crate. This import is typically
/// used to provide functionality for generating SQL write expressions, such as
/// insert or update statements, for database operations.
use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

pub(crate) async fn SetIntValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(intValue) = value.as_i64() {
        let expression =
            GetWriteExpression(&WriteToDBType::InsertOrUpdateNumberValue.to_string()).unwrap();
        let transactionResult = executeAsync(
            &expression,
            &[formValueId, fieldId, &intValue, userId],
            transaction,
        )
        .await?;

        affectedRows += transactionResult.rows_affected();
    } else {
        return Err(WeldsError::Other(anyhow::anyhow!(
            "Invalid integer mumber value format: {:?}",
            value
        )));
    }

    Ok(affectedRows)
}

pub(crate) async fn SetFloatValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(floatValue) = value.as_f64() {
        let expression =
            GetWriteExpression(&WriteToDBType::InsertOrUpdateNumberValue.to_string()).unwrap();
        let transactionResult = executeAsync(
            &expression,
            &[formValueId, fieldId, &floatValue, userId],
            transaction,
        )
        .await?;

        affectedRows += transactionResult.rows_affected();
    } else {
        return Err(WeldsError::Other(anyhow::anyhow!(
            "Invalid float number value format: {:?}",
            value
        )));
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateNumberValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = GetWriteExpression(&WriteToDBType::DeactivateNumberValue.to_string()).unwrap();
    let transactionResult =
        executeAsync(&expression, &[formValueId, fieldId, userId], transaction).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
