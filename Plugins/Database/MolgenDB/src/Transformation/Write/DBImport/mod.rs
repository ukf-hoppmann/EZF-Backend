/// Provides functions for importing and inserting form values, enum options, and field options into the database.
///
/// # Modules
/// - `DatasetImporter`: Handles dataset import operations.
/// - `Patient`: Handles patient-related import operations.
/// - `ProcessDataset`: Handles dataset processing operations.
/// - `ProcessTemplatesLoader`: Handles template loading for processes.
///
/// # Functions
///
/// ## `InsertFormFormValues`
/// Inserts form values for a patient and process into the database.
///
/// - `patientId`: The ID of the patient.
/// - `processValueId`: The ID of the process value.
/// - `formValueId`: The ID of the form value.
/// - `field`: The field to insert.
/// - `insertFormFormValuesExpression`: The SQL expression for insertion.
/// - `userId`: The ID of the user performing the operation.
/// - `transaction`: The database transaction client.
///
/// Returns the number of affected rows or an error.
///
/// ## `ImportEnumOptions`
/// Imports enum options for a field and form into the database.
///
/// - `insertEnumOptionExpression`: The SQL expression for inserting enum options.
/// - `fieldId`: The ID of the field.
/// - `formId`: The ID of the form.
/// - `userId`: The ID of the user performing the operation.
/// - `enumOptions`: The enum options to import.
/// - `transaction`: The database transaction client.
///
/// Returns the number of affected rows or an error.
///
/// ## `ImportFieldOptions`
/// Imports field options for a field and form into the database.
///
/// - `insertFieldOptionExpression`: The SQL expression for inserting field options.
/// - `fieldId`: The ID of the field.
/// - `formId`: The ID of the form.
/// - `userId`: The ID of the user performing the operation.
/// - `fieldOptions`: The field options to import.
/// - `transaction`: The database transaction client.
///
/// Returns the number of affected rows or an error.
pub(crate) mod DatasetImporter;
pub(crate) mod Patient;
pub(crate) mod ProcessDataset;
pub(crate) mod ProcessTemplatesLoader;

use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::Scheme::{EnumOptionsResultData, FieldOptionsResultData, FormValueIdResultData},
};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::Data::FieldCore::{EnumOption, Field, FieldOption};
use Infrastructure::Datasource::QueryType;

pub(crate) async fn InsertFormFormValues(
    patientId: &String,
    processValueId: &String,
    formValueId: &String,
    field: &Field,
    insertFormFormValuesExpression: &str,
    userId: &String,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let fieldId = field.field_id.as_ref().unwrap();
    let fieldOption = match field.field_options.as_ref() {
        Some(options) => {
            if !field.field_value.is_null() {
                let found = options.iter().find(|o| {
                    o.id.as_ref()
                        .unwrap()
                        .eq(&field.field_value.as_str().unwrap_or(""))
                });
                found
            } else {
                None
            }
        }
        None => None,
    };
    if let Some(formFieldOption) = fieldOption {
        let ref option = formFieldOption.option;
        let expression =
            GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string()).unwrap();
        let childFormValueIdResult = fetchDataAsync::<FormValueIdResultData>(
            &expression,
            &[patientId, processValueId, option],
            transaction,
        )
        .await?;
        if !childFormValueIdResult.is_empty() {
            let childFormValueId = &childFormValueIdResult.first().unwrap().id;
            let transactionResult = executeAsync(
                insertFormFormValuesExpression,
                &[formValueId, childFormValueId, fieldId, userId],
                transaction,
            )
            .await?;
            affectedRows += transactionResult.rows_affected();
        }
    }
    Ok(affectedRows)
}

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

pub(crate) async fn ImportFieldOptions(
    insertFieldOptionExpression: &str,
    fieldId: &String,
    formId: &String,
    userId: &String,
    fieldOptions: Option<&mut Vec<FieldOption>>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    match fieldOptions {
        Some(fields) => {
            let expression =
                GetQueryExpression(&QueryType::QueryFieldOptionsResultData.to_string()).unwrap(); // GKO - TODO: Create separate query and result data for field options
            let optionResult = fetchDataAsync::<FieldOptionsResultData>(
                &expression,
                &[&false, fieldId, formId],
                transaction,
            )
            .await?;

            for fieldOption in fields.into_iter() {
                let fieldOptionId;
                let foundFieldOptionId = optionResult
                    .iter()
                    .find(|s| s.id.eq(fieldOption.id.as_ref().unwrap_or(&String::new())));
                if foundFieldOptionId.is_none() {
                    if fieldOption.id.is_none() {
                        fieldOptionId = uuid::Uuid::new_v4().to_string();
                    } else {
                        fieldOptionId = fieldOption.id.as_ref().unwrap().clone();
                    }
                } else {
                    fieldOptionId = foundFieldOptionId.unwrap().id.clone();
                }

                let active = match fieldOption.active {
                    Some(a) => a,
                    None => {
                        fieldOption.active = Some(true);
                        true
                    }
                };

                let transactionResult = executeAsync(
                    insertFieldOptionExpression,
                    &[
                        &fieldOptionId,
                        fieldId,
                        &fieldOption.option,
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
