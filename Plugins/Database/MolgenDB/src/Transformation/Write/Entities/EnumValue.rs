/// Asynchronously sets the value of an enum field in the database for a given form value and field.
///
/// If the provided `value` is a string (representing the enum ID), this function constructs
/// an insert or update SQL expression and executes it using the provided transaction context.
/// The number of affected rows is returned.
///
/// # Arguments
/// * `formValueId` - The identifier of the form value to update.
/// * `fieldId` - The identifier of the field whose value is being set.
/// * `userId` - The identifier of the user performing the operation.
/// * `value` - The new value to set, expected to be a JSON string representing the enum ID.
/// * `transaction` - The database transaction context to use for executing the operation.
///
/// # Returns
/// Returns the number of affected rows on success, or a `WeldsError` wrapped in `anyhow::Result` on failure.
///
/// # Errors
/// Returns an error if the SQL expression cannot be retrieved or if the database operation fails.
///
/// # Example
/// ```ignore
/// let affected = SetEnumValue(&form_value_id, &field_id, &user_id, &json_value, transaction).await?;
/// ```
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;
use crate::{
    DataAccess::SqlAssets::get_write_expression,
    Transformation::Write::Entities::reduced_owner_unique_values,
};

pub(crate) async fn SetEnumValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    value: &Value,
    unique_values: Option<Vec<(String, Value)>>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(enumId) = value.as_str() {
        let reduced_unique_value = reduced_owner_unique_values(formValueId, unique_values);

        let can_persist = reduced_unique_value
            .iter()
            .find(|s| { s.1.as_str().unwrap().eq(enumId) })
            .is_none();

        if can_persist {
            let expression = get_write_expression(WriteToDBType::InsertOrUpdateEnumValue)?;
            let transactionResult = executeAsync(
                &expression,
                &[
                    &formValueId.to_string(),
                    &fieldId.to_string(),
                    &enumId.to_string(),
                    &userId.to_string(),
                ],
                transaction
            ).await?;
            affectedRows += transactionResult.rows_affected();
        } else {
            return Err(WeldsError::InsertFailed(format!("- duplicate enum id value: {}", enumId)));
        }
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateEnumValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = get_write_expression(WriteToDBType::DeactivateEnumValue)?;
    let transactionResult = executeAsync(
        &expression,
        &[&formValueId.to_string(), &fieldId.to_string(), &userId.to_string()],
        transaction
    ).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
