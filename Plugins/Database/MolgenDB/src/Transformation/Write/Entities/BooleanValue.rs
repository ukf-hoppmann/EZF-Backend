/// Asynchronously sets a boolean value in the database for a given form value, field, and user.
///
/// # Arguments
///
/// * `formValueId` - A reference to the ID of the form value.
/// * `fieldId` - A reference to the ID of the field.
/// * `userId` - A reference to the ID of the user performing the operation.
/// * `value` - A reference to a `serde_json::Value` expected to contain a boolean.
/// * `transaction` - A reference to a database transaction client.
///
/// # Returns
///
/// Returns a `Result` containing the number of affected rows (`u64`) on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if the database operation fails or if the write expression cannot be retrieved.
///
/// # Example
///
/// ```ignore
/// let affected = SetBoolValue(&form_value_id, &field_id, &user_id, &json_value, &transaction).await?;
/// ```
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

use crate::DataAccess::SqlAssets::get_write_expression;

pub(crate) async fn SetBoolValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    value: &Value,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(boolValue) = value.as_bool() {
        let field_by_unique_field_values =
            crate::Transformation::Query::Entities::UniqueFieldValues::GetUniqueFieldValues(
                &fieldId,
                transaction
            ).await?;

        let can_persist = match field_by_unique_field_values.as_ref() {
            Some(unique_values) => {
                unique_values.iter().all(|v| {
                    let ret = match v.as_bool() {
                        Some(existing_bool) => existing_bool != boolValue,
                        None => true,
                    };
                    ret
                })
            }
            None => true,
        };

        if can_persist {
            let expression = get_write_expression(WriteToDBType::InsertOrUpdateBooleanValue)?;
            let transactionResult = executeAsync(
                &expression,
                &[&formValueId.to_string(), &fieldId.to_string(), &boolValue, &userId.to_string()],
                transaction
            ).await?;

            affectedRows += transactionResult.rows_affected();
        } else {
            return Err(
                WeldsError::InsertFailed(format!("- duplicate boolean value: {}", boolValue))
            );
        }
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateBooleanValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = get_write_expression(WriteToDBType::DeactivateBooleanValue)?;
    let transactionResult = executeAsync(
        &expression,
        &[&formValueId.to_string(), &fieldId.to_string(), &userId.to_string()],
        transaction
    ).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
