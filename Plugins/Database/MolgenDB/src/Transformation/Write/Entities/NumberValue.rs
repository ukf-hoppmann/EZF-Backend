/// Sets an integer value in the database for a given form value, field, and user.
///
/// # Arguments
/// * `formValueId` - The ID of the form value to update or insert.
/// * `fieldId` - The ID of the field associated with the value.
/// * `userId` - The ID of the user performing the operation.
/// * `value` - The JSON value expected to contain an integer.
/// * `transaction` - The database transaction client.
///
/// # Returns
/// Returns the number of affected rows on success, or a `WeldsError` if the value is not a valid integer or if the database operation fails.
///
/// # Errors
/// Returns an error if the provided value is not a valid integer or if the database operation fails.
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;
use crate::DataAccess::SqlAssets::get_write_expression;

pub(crate) async fn SetIntValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    value: &Value,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(intValue) = value.as_i64() {
        let field_by_unique_field_values =
            crate::Transformation::Query::Entities::UniqueFieldValues::GetUniqueFieldValues(
                &fieldId,
                transaction
            ).await?;

        let can_persist = match field_by_unique_field_values.as_ref() {
            Some(unique_values) => {
                unique_values.iter().all(|v| {
                    let ret = match v.as_i64() {
                        Some(existing_int) => existing_int != intValue,
                        None => true,
                    };
                    ret
                })
            }
            None => true,
        };

        if can_persist {
            let expression = get_write_expression(WriteToDBType::InsertOrUpdateNumberValue)?;
            let transactionResult = executeAsync(
                &expression,
                &[&formValueId.to_string(), &fieldId.to_string(), &intValue, &userId.to_string()],
                transaction
            ).await?;

            affectedRows += transactionResult.rows_affected();
        } else {
            return Err(
                WeldsError::InsertFailed(format!("- duplicate integer value: {}", intValue))
            );
        }
    } else {
        return Err(
            WeldsError::Other(anyhow::anyhow!("Invalid integer mumber value format: {:?}", value))
        );
    }

    Ok(affectedRows)
}

pub(crate) async fn SetFloatValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    value: &Value,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(floatValue) = value.as_f64() {
        let field_by_unique_field_values =
            crate::Transformation::Query::Entities::UniqueFieldValues::GetUniqueFieldValues(
                &fieldId,
                transaction
            ).await?;

        let can_persist = match field_by_unique_field_values.as_ref() {
            Some(unique_values) => {
                unique_values.iter().all(|v| {
                    let ret = match v.as_f64() {
                        Some(existing_float) => existing_float != floatValue,
                        None => true,
                    };
                    ret
                })
            }
            None => true,
        };

        if can_persist {
            let expression = get_write_expression(WriteToDBType::InsertOrUpdateNumberValue)?;
            let transactionResult = executeAsync(
                &expression,
                &[&formValueId.to_string(), &fieldId.to_string(), &floatValue, &userId.to_string()],
                transaction
            ).await?;

            affectedRows += transactionResult.rows_affected();
        } else {
            return Err(
                WeldsError::InsertFailed(format!("- duplicate float value: {}", floatValue))
            );
        }
    } else {
        return Err(
            WeldsError::Other(anyhow::anyhow!("Invalid float number value format: {:?}", value))
        );
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateNumberValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = get_write_expression(WriteToDBType::DeactivateNumberValue)?;
    let transactionResult = executeAsync(
        &expression,
        &[&formValueId.to_string(), &fieldId.to_string(), &userId.to_string()],
        transaction
    ).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
