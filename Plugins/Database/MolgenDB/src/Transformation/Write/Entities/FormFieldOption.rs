/// Sets the value of a field option for a given form, field, and user.
///
/// If the provided `value` can be interpreted as a string (option ID), this function
/// executes an insert or update operation for the form field option in the database.
/// The operation is performed within the context of the provided transaction.
///
/// # Arguments
///
/// * `formId` - The identifier of the form.
/// * `fieldId` - The identifier of the field.
/// * `userId` - The identifier of the user performing the operation.
/// * `value` - The value to set, expected to be a JSON string representing the option ID.
/// * `transaction` - The database transaction context.
///
/// # Returns
///
/// Returns the number of affected rows as a `Result<u64, WeldsError>`.
///
/// # Errors
///
/// Returns an error if the database operation fails.
use crate::DataAccess::SqlScripts::GetWriteExpression;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

pub(crate) async fn SetFormFieldOptions(
    formId: &str,
    fieldId: &str,
    userId: &str,
    option_values: Option<&[String]>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(options_ids) = option_values {
        let expression = GetWriteExpression(
            &WriteToDBType::InsertOrUpdateFormFieldOptions.to_string()
        ).unwrap();
        for option_id in options_ids {
            let transactionResult = executeAsync(
                &expression,
                &[&formId.to_string(), &fieldId.to_string(), option_id, &userId.to_string()],
                transaction
            ).await?;
            affectedRows += transactionResult.rows_affected();
        }
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateFormFieldOptions(
    formId: &str,
    fieldId: &str,
    userId: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = GetWriteExpression(
        &WriteToDBType::DeactivateFormFieldOptions.to_string()
    ).unwrap();
    let transactionResult = executeAsync(
        &expression,
        &[&formId.to_string(), &fieldId.to_string(), &userId.to_string()],
        transaction
    ).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
