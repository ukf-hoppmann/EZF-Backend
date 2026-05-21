/// Asynchronously sets a text value in the database for a given form value, field, and user.
///
/// # Arguments
///
/// * `formValueId` - A reference to the ID of the form value.
/// * `fieldId` - A reference to the ID of the field.
/// * `userId` - A reference to the ID of the user performing the operation.
/// * `value` - A reference to a `serde_json::Value` expected to be a string representing the text value to store.
/// * `transaction` - A reference to a database client implementing the `Client` trait, used for transactional execution.
///
/// # Returns
///
/// Returns a `Result` containing the number of affected rows (`u64`) on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if the provided `value` is not a string or if the database operation fails.
///
/// # Example
///
/// ```rust,ignore
/// let affected = SetTextValue(&form_value_id, &field_id, &user_id, &json_value, transaction).await?;
/// ```
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;
use crate::DataAccess::SqlAssets::get_write_expression;

pub(crate) async fn SetTextValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    value: &Value,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(strValue) = value.as_str() {
        let field_by_unique_field_values =
            crate::Transformation::Query::Entities::UniqueFieldValues::GetUniqueFieldValues(
                &fieldId,
                transaction
            ).await?;

        let can_persist = match field_by_unique_field_values.as_ref() {
            Some(unique_values) => {
                unique_values.iter().all(|v| {
                    let ret = match v.as_str() {
                        Some(existing_str) => existing_str.ne(strValue),
                        None => true,
                    };
                    ret
                })
            }
            None => true,
        };

        if can_persist {
            let expression = get_write_expression(WriteToDBType::InsertOrUpdateTextValue)?;
            let transactionResult = executeAsync(
                &expression,
                &[
                    &formValueId.to_string(),
                    &fieldId.to_string(),
                    &strValue.to_string(),
                    &userId.to_string(),
                ],
                transaction
            ).await?;

            affectedRows += transactionResult.rows_affected();
        } else {
            return Err(WeldsError::InsertFailed(format!("- duplicate string value: {}", strValue)));
        }
    } else {
        return Err(WeldsError::Other(anyhow::anyhow!("Invalid text value format: {:?}", value)));
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateTextValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = get_write_expression(WriteToDBType::DeactivateTextValue)?;
    let transactionResult = executeAsync(
        &expression,
        &[&formValueId.to_string(), &fieldId.to_string(), &userId.to_string()],
        transaction
    ).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
