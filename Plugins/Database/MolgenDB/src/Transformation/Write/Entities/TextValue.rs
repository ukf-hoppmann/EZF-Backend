/// Imports the `GetWriteExpression` module from `crate::DataAccess::SqlScripts`.
///
/// This import provides access to SQL script utilities, specifically for generating
/// write expressions used in database operations. The `GetWriteExpression` module
/// typically contains functions or traits that assist in constructing SQL statements
/// for writing data to the database.
use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

pub(crate) async fn SetTextValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(strValue) = value.as_str() {
        let expression =
            GetWriteExpression(&WriteToDBType::InsertOrUpdateTextValue.to_string()).unwrap();
        let transactionResult = executeAsync(
            &expression,
            &[formValueId, fieldId, &strValue.to_string(), userId],
            transaction,
        )
        .await?;

        affectedRows += transactionResult.rows_affected();
    } else {
        return Err(WeldsError::Other(anyhow::anyhow!(
            "Invalid text value format: {:?}",
            value
        )));
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateTextValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = GetWriteExpression(&WriteToDBType::DeactivateTextValue.to_string()).unwrap();
    let transactionResult =
        executeAsync(&expression, &[formValueId, fieldId, userId], transaction).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
