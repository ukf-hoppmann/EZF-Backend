use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

pub(crate) async fn SetBoolValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(boolValue) = value.as_bool() {
        let expression =
            GetWriteExpression(&WriteToDBType::InsertOrUpdateBooleanValue.to_string()).unwrap();
        let transactionResult = executeAsync(
            &expression,
            &[formValueId, fieldId, &boolValue, userId],
            transaction,
        )
        .await?;

        affectedRows += transactionResult.rows_affected();
    }

    Ok(affectedRows)
}
