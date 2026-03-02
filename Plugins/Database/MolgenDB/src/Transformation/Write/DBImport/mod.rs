/// Imports enumeration options for a specific field and form into the database.
///
/// This asynchronous function processes a list of `EnumOption` values, checks if each option already exists,
/// generates a new UUID if necessary, and inserts or updates the option in the database using the provided SQL expression.
/// The number of affected rows is accumulated in `affectedRows`.
///
/// # Arguments
/// * `fieldId` - The ID of the field for which enum options are being imported.
/// * `formId` - The ID of the form associated with the field.
/// * `userId` - The ID of the user performing the import.
/// * `enumOptions` - An optional reference to a vector of `EnumOption` values to import.
/// * `affectedRows` - A mutable reference to a counter tracking the number of affected rows.
/// * `insertEnumOptionExpression` - The SQL expression used to insert or update enum options.
/// * `transaction` - The database transaction client.
///
/// # Returns
/// Returns a `Result` containing the total number of affected rows or a `WeldsError` if an error occurs.
///
/// # Errors
/// Returns an error if fetching existing enum options or executing the insert/update operation fails.
///
/// # Example
/// ```rust
/// let affected_rows = 0;
/// let result = ImportEnumOptions(
///     &field_id,
///     &form_id,
///     &user_id,
///     Some(&enum_options),
///     &mut affected_rows,
///     &insert_expression,
///     &transaction_client,
/// ).await?;
/// ```
pub(crate) mod DatasetImporter;
pub(crate) mod Patient;
pub(crate) mod ProcessDataset;
pub(crate) mod ProcessTemplatesLoader;

use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionsResultData,
};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::Data::FieldCore::EnumOption;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn ImportEnumOptions(
    insertEnumOptionExpression: &str,
    fieldId: &String,
    formId: &String,
    userId: &String,
    enumOptions: Option<&mut Vec<EnumOption>>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    match enumOptions {
        Some(enums) => {
            let expression =
                GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string()).unwrap();
            let optionResult = fetchDataAsync::<EnumOptionsResultData>(
                &expression,
                &[&false, fieldId, formId],
                transaction,
            )
            .await?;

            for enumOption in enums.into_iter() {
                let enumOptionId;
                let foundEnumOptionId = optionResult
                    .iter()
                    .find(|s| s.id.eq(enumOption.id.as_ref().unwrap_or(&String::new())));
                if foundEnumOptionId.is_none() {
                    if enumOption.id.is_none() {
                        enumOptionId = uuid::Uuid::new_v4().to_string();
                    } else {
                        enumOptionId = enumOption.id.as_ref().unwrap().clone();
                    }
                } else {
                    enumOptionId = foundEnumOptionId.unwrap().id.clone();
                }

                let active = match enumOption.active {
                    Some(a) => a,
                    None => {
                        enumOption.active = Some(true);
                        true
                    }
                };

                let transactionResult = executeAsync(
                    insertEnumOptionExpression,
                    &[
                        &enumOptionId,
                        fieldId,
                        &enumOption.option,
                        enumOption.position.as_ref().unwrap(),
                        &active,
                        userId,
                    ],
                    transaction,
                )
                .await?;
                affectedRows += transactionResult.rows_affected();
            }
        }
        _ => (),
    }

    Ok(affectedRows)
}
