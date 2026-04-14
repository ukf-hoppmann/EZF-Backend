/// Imports the `GetWriteExpression` trait or function from the `SqlScripts` module,
/// located within the `DataAccess` module of the current crate.
///
/// This import is typically used to provide SQL write expression generation functionality,
/// which may be utilized for constructing or formatting SQL statements for database operations.
use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

pub(crate) async fn SetBoolValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(boolValue) = value.as_bool() {
        let expression = GetWriteExpression(
            &WriteToDBType::InsertOrUpdateBooleanValue.to_string()
        ).unwrap();
        let transactionResult = executeAsync(
            &expression,
            &[formValueId, fieldId, &boolValue, userId],
            transaction
        ).await?;

        affectedRows += transactionResult.rows_affected();
    }

    Ok(affectedRows)
}

pub(crate) async fn _InvalidateBooleanValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = GetWriteExpression(
        &WriteToDBType::DeactivateBooleanValue.to_string()
    ).unwrap();
    let transactionResult = executeAsync(
        &expression,
        &[formValueId, fieldId, userId],
        transaction
    ).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
