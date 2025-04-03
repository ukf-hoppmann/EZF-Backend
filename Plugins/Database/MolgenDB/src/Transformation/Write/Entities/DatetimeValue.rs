use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::executeAsync;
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
        }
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
    if let Some(dateStr) = value.as_str() {
        let valueResult = chrono::NaiveDateTime::parse_from_str(dateStr, "%Y-%m-%d %H:%M:%S");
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
        }
    }

    Ok(affectedRows)
}
