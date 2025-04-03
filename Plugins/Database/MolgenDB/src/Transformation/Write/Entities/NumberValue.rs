use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::executeAsync;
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
    }

    Ok(affectedRows)
}
