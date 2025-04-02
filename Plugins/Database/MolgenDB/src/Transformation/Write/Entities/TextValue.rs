use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::executeAsync;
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
    }

    Ok(affectedRows)
}
