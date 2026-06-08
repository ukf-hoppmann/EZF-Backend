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
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;
use crate::{
    DataAccess::SqlAssets::{ NULL_UUID, NULL_VALUE, get_write_expression },
    InternalData::KindOfOptionType,
};
use Entities::Data::{ FieldCore::FieldOption, FormCore::Form };

pub(crate) async fn SetFormFieldOptions(
    formId: &str,
    fieldId: &str,
    userId: &str,
    child_forms: Option<&Vec<Form>>,
    field_options: Option<&Vec<FieldOption>>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;

    let expression = get_write_expression(WriteToDBType::InsertOrUpdateFormFieldOptions)?;
    if let Some(options) = field_options {
        for field_option in options {
            let mut field_option_value = field_option.value
                .as_ref()
                .unwrap_or(&NULL_VALUE.to_string())
                .to_lowercase();
            let option_type = field_option.option
                .to_uppercase()
                .parse::<KindOfOptionType>()
                .map_err(|_| WeldsError::ActionCanceled)?;

            let pivot_values = match option_type {
                | KindOfOptionType::UNIQUE_FIELDVALUE
                | KindOfOptionType::REQUIRED_FIELD
                | KindOfOptionType::SINGLE_CHILD_FORMVALUE =>
                    (
                        formId,
                        fieldId,
                        field_option.option.as_str(),
                        field_option.value.as_ref().unwrap().as_str(),
                    ),
                KindOfOptionType::CHILD_FORMVALUE_LABEL => {
                    if field_option_value == NULL_VALUE {
                        field_option_value = NULL_UUID.to_string();
                    }
                    let pivot_form_id = match child_forms {
                        Some(childs) => {
                            let found_form = childs.iter().find(|&form| {
                                let found_field = form.form_fields
                                    .as_ref()
                                    .unwrap()
                                    .iter()
                                    .find(|&field| {
                                        field.field_id
                                            .as_ref()
                                            .unwrap()
                                            .to_lowercase()
                                            .eq(&field_option_value)
                                    });
                                found_field.is_some()
                            });
                            let form_id = match found_form {
                                Some(form) => form.form_id.as_ref().unwrap().as_str(),
                                None => NULL_UUID,
                            };
                            form_id
                        }
                        None => NULL_UUID, // should never happens !!!!
                    };
                    let option_value = if field_option_value != NULL_UUID {
                        &field_option_value
                    } else {
                        NULL_VALUE
                    };
                    (
                        pivot_form_id,
                        field_option_value.as_str(),
                        field_option.option.as_str(),
                        option_value,
                    )
                }
                _ => (formId, fieldId, field_option.option.as_str(), NULL_VALUE), // no option type found
            };

            let transactionResult = executeAsync(
                &expression,
                &[
                    &pivot_values.0.to_string(), // form
                    &pivot_values.1.to_string(), // field
                    &pivot_values.2.to_string(), // option name
                    &pivot_values.3.to_string(), // value
                    &fieldId.to_string(),
                    &userId.to_string(),
                ],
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
    child_forms: Option<&Vec<Form>>,
    field_options: Option<&Vec<FieldOption>>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = get_write_expression(WriteToDBType::DeactivateFormFieldOptions)?;
    if let Some(options) = field_options {
        for field_option in options {
            let mut field_option_value = field_option.value
                .as_ref()
                .unwrap_or(&NULL_VALUE.to_string())
                .to_lowercase();
            let option_type = field_option.option
                .to_uppercase()
                .parse::<KindOfOptionType>()
                .map_err(|_| WeldsError::ActionCanceled)?;

            let pivot_ids = match option_type {
                | KindOfOptionType::UNIQUE_FIELDVALUE
                | KindOfOptionType::REQUIRED_FIELD
                | KindOfOptionType::SINGLE_CHILD_FORMVALUE =>
                    (formId, fieldId, field_option.option.as_str()),
                KindOfOptionType::CHILD_FORMVALUE_LABEL => {
                    if field_option_value == NULL_VALUE {
                        field_option_value = NULL_UUID.to_string();
                    }

                    let pivot_form_id = match child_forms {
                        Some(childs) => {
                            let found_form = childs.iter().find(|&form| {
                                let found_field = form.form_fields
                                    .as_ref()
                                    .unwrap()
                                    .iter()
                                    .find(|&field| {
                                        field.field_id
                                            .as_ref()
                                            .unwrap()
                                            .to_lowercase()
                                            .eq(&field_option_value)
                                    });
                                found_field.is_some()
                            });
                            let form_id = match found_form {
                                Some(form) => form.form_id.as_ref().unwrap().as_str(),
                                None => NULL_UUID,
                            };
                            form_id
                        }
                        None => NULL_UUID, // should never happens !!!!
                    };
                    (pivot_form_id, field_option_value.as_str(), field_option.option.as_str())
                }
                _ => (formId, fieldId, field_option.option.as_str()),
            };

            let transactionResult = executeAsync(
                &expression,
                &[
                    &pivot_ids.0.to_string(),
                    &pivot_ids.1.to_string(),
                    &pivot_ids.2.to_string(),
                    &fieldId.to_string(),
                ],
                transaction
            ).await?;
            affectedRows += transactionResult.rows_affected();
        }
    }

    Ok(affectedRows)
}
