/// Sets the value for a field option in the database for a given form, field, and user.
///
/// This function attempts to extract a string value from the provided `serde_json::Value`.
/// If successful, it constructs a SQL expression for inserting or updating the field option value,
/// and executes it asynchronously within the provided transaction context.
///
/// # Arguments
/// * `formId` - The identifier of the form.
/// * `fieldId` - The identifier of the field.
/// * `userId` - The identifier of the user performing the operation.
/// * `value` - The JSON value representing the option to be set. Only string values are processed.
/// * `transaction` - The database transaction context implementing the `Client` trait.
///
/// # Returns
/// Returns the number of affected rows as `u64` on success, or a `WeldsError` wrapped in `anyhow::Result` on failure.
///
/// # Errors
/// Returns an error if the SQL expression cannot be retrieved, the value is not a string,
/// or if the database operation fails.
///
/// # Example
/// ```ignore
/// let affected = SetFieldOptionValue(&form_id, &field_id, &user_id, &json_value, transaction).await?;
/// ```
use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

pub(crate) async fn SetFieldOptionValue(
    formId: &str,
    fieldId: &str,
    userId: &str,
    value: &Value,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(optionId) = value.as_str() {
        let expression = GetWriteExpression(
            &WriteToDBType::InsertOrUpdateFormFieldOptionsValue.to_string()
        ).unwrap();

        let transactionResult = executeAsync(
            &expression,
            &[
                &formId.to_string(),
                &fieldId.to_string(),
                &optionId.to_string(),
                &userId.to_string(),
            ],
            transaction
        ).await?;
        affectedRows += transactionResult.rows_affected();
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateFieldOptionValue(
    formId: &str,
    fieldId: &str,
    userId: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = GetWriteExpression(
        &WriteToDBType::DeactivateFormFieldOptionsValue.to_string()
    ).unwrap();
    let transactionResult = executeAsync(
        &expression,
        &[&formId.to_string(), &fieldId.to_string(), &userId.to_string()],
        transaction
    ).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
