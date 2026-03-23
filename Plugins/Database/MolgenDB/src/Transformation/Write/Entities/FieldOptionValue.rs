use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

pub(crate) async fn SetFieldOptionValue(
    formId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(optionId) = value.as_str() {
        let expression =
            GetWriteExpression(&WriteToDBType::InsertOrUpdateFormFieldOptionsValue.to_string())
                .unwrap();

        let transactionResult = executeAsync(
            &expression,
            &[formId, fieldId, &optionId.to_string(), userId],
            transaction,
        )
        .await?;
        affectedRows += transactionResult.rows_affected();
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateFieldOptionValue(
    formId: &String,
    fieldId: &String,
    userId: &String,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression =
        GetWriteExpression(&WriteToDBType::DeactivateFormFieldOptionsValue.to_string()).unwrap();
    let transactionResult =
        executeAsync(&expression, &[formId, fieldId, userId], transaction).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
