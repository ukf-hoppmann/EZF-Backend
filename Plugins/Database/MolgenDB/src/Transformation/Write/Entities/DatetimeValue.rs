/// Sets a date value in the database for a given form value, field, and user.
///
/// # Arguments
/// * `formValueId` - The ID of the form value as a string reference.
/// * `fieldId` - The ID of the field as a string reference.
/// * `userId` - The ID of the user as a string reference.
/// * `value` - The JSON value containing the date as a string (expected format: "%Y-%m-%d").
/// * `transaction` - A reference to the database client/transaction.
///
/// # Returns
/// Returns the number of affected rows on success, or a `WeldsError` on failure.
///
/// # Errors
/// Returns an error if the date format is invalid or if the database operation fails.
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;
use crate::DataAccess::SqlAssets::get_write_expression;

pub(crate) async fn SetDateValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    value: &Value,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(dateStr) = value.as_str() {
        let field_by_unique_field_values =
            crate::Transformation::Query::Entities::UniqueFieldValues::GetUniqueFieldValues(
                &fieldId,
                transaction
            ).await?;

        let can_persist = match field_by_unique_field_values.as_ref() {
            Some(unique_values) => {
                unique_values.iter().all(|v| {
                    let ret = match v.as_str() {
                        Some(existing_str) => existing_str.ne(dateStr),
                        None => true,
                    };
                    ret
                })
            }
            None => true,
        };

        if can_persist {
            let valueResult = chrono::NaiveDate::parse_from_str(dateStr, "%Y-%m-%d");
            if let Ok(date) = valueResult.as_ref() {
                let expression = get_write_expression(WriteToDBType::InsertOrUpdateDatetimeValue)?;
                let transactionResult = executeAsync(
                    &expression,
                    &[&formValueId.to_string(), &fieldId.to_string(), date, &userId.to_string()],
                    transaction
                ).await?;

                affectedRows += transactionResult.rows_affected();
            } else {
                return Err(WeldsError::InsertFailed(format!("- invalid date format: {}", dateStr)));
            }
        } else {
            return Err(WeldsError::InsertFailed(format!("- duplicate date value: {}", dateStr)));
        }
    } else {
        return Err(WeldsError::Other(anyhow::anyhow!("Invalid data value format: {:?}", value)));
    }

    Ok(affectedRows)
}

pub(crate) async fn SetDatetimeValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    value: &Value,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(datetimeStr) = value.as_str() {
        let field_by_unique_field_values =
            crate::Transformation::Query::Entities::UniqueFieldValues::GetUniqueFieldValues(
                &fieldId,
                transaction
            ).await?;

        let can_persist = match field_by_unique_field_values.as_ref() {
            Some(unique_values) => {
                unique_values.iter().all(|v| {
                    let ret = match v.as_str() {
                        Some(existing_str) => existing_str.ne(datetimeStr),
                        None => true,
                    };
                    ret
                })
            }
            None => true,
        };

        if can_persist {
            let valueResult = chrono::NaiveDateTime::parse_from_str(datetimeStr, "%Y-%m-%dT%H:%M");
            if let Ok(timestamp) = valueResult.as_ref() {
                let expression = get_write_expression(WriteToDBType::InsertOrUpdateDatetimeValue)?;
                let transactionResult = executeAsync(
                    &expression,
                    &[
                        &formValueId.to_string(),
                        &fieldId.to_string(),
                        timestamp,
                        &userId.to_string(),
                    ],
                    transaction
                ).await?;

                affectedRows += transactionResult.rows_affected();
            } else {
                return Err(
                    WeldsError::InsertFailed(format!("- invalid datetime format: {}", datetimeStr))
                );
            }
        } else {
            return Err(
                WeldsError::InsertFailed(format!("- duplicate date value: {}", datetimeStr))
            );
        }
    } else {
        return Err(WeldsError::Other(anyhow::anyhow!("Invalid time value format: {:?}", value)));
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateDateTimeValue(
    formValueId: &str,
    fieldId: &str,
    userId: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = get_write_expression(WriteToDBType::DeactivateDatetimeValue)?;
    let transactionResult = executeAsync(
        &expression,
        &[&formValueId.to_string(), &fieldId.to_string(), &userId.to_string()],
        transaction
    ).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
