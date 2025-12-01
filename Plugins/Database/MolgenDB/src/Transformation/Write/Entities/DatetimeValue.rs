/// Imports the `GetWriteExpression` trait or function from the `SqlScripts` module,
/// which is part of the `DataAccess` submodule in the current crate.
///
/// This import is typically used to provide SQL write expression generation
/// functionality for database operations within the module.
use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

pub(crate) async fn SetDateValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(dateStr) = value.as_str() {
        let valueResult = chrono::NaiveDate::parse_from_str(dateStr, "%Y-%m-%d");
        if let Ok(date) = valueResult.as_ref() {
            let expression =
                GetWriteExpression(&WriteToDBType::InsertOrUpdateDatetimeValue.to_string())
                    .unwrap();
            let transactionResult = executeAsync(
                &expression,
                &[formValueId, fieldId, date, userId],
                transaction,
            )
            .await?;

            affectedRows += transactionResult.rows_affected();
        } else {
            return Err(WeldsError::InsertFailed(format!(
                "Invalid date format: {}",
                dateStr
            )));
        }
    } else {
        return Err(WeldsError::Other(anyhow::anyhow!(
            "Invalid data value format: {:?}",
            value
        )));
    }

    Ok(affectedRows)
}

pub(crate) async fn SetDatetimeValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(datetimeStr) = value.as_str() {
        let valueResult = chrono::NaiveDateTime::parse_from_str(datetimeStr, "%Y-%m-%dT%H:%M");
        if let Ok(timestamp) = valueResult.as_ref() {
            let expression =
                GetWriteExpression(&WriteToDBType::InsertOrUpdateDatetimeValue.to_string())
                    .unwrap();
            let transactionResult = executeAsync(
                &expression,
                &[formValueId, fieldId, timestamp, userId],
                transaction,
            )
            .await?;

            affectedRows += transactionResult.rows_affected();
        } else {
            return Err(WeldsError::InsertFailed(format!(
                "Invalid datetime format: {}",
                datetimeStr
            )));
        }
    } else {
        return Err(WeldsError::Other(anyhow::anyhow!(
            "Invalid time value format: {:?}",
            value
        )));
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateDatetimeValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression =
        GetWriteExpression(&WriteToDBType::DeactivateDatetimeValue.to_string()).unwrap();
    let transactionResult =
        executeAsync(&expression, &[formValueId, fieldId, userId], transaction).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
