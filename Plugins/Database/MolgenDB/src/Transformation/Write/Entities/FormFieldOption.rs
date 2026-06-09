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
use crate::{ DataAccess::SqlAssets::get_write_expression, InternalData::KindOfOptionType };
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
            let option_type = field_option.option
                .to_uppercase()
                .parse::<KindOfOptionType>()
                .map_err(|_| WeldsError::ActionCanceled)?;

            match option_type {
                | KindOfOptionType::UNIQUE_FIELDVALUE
                | KindOfOptionType::REQUIRED_FIELD
                | KindOfOptionType::SINGLE_CHILD_FORMVALUE => {
                    let option_value = match field_option.active.unwrap_or(false) {
                        true => "true".to_string(),
                        false => "false".to_string(),
                    };

                    let transactionResult = executeAsync(
                        &expression,
                        &[
                            &formId.to_string(), // form
                            &fieldId.to_string(), // field
                            &field_option.option, // option name
                            &option_value, // value
                            &userId.to_string(),
                        ],
                        transaction
                    ).await?;
                    affectedRows += transactionResult.rows_affected();
                }
                KindOfOptionType::CHILD_FORMVALUE_LABEL => {
                    match field_option.value.as_ref() {
                        Some(opt_values) => {
                            let values = match opt_values.on.as_ref() {
                                Some(v) => Some(v.clone()),
                                None => None,
                            };
                            if let Some(on) = values {
                                for child_field_id in on.iter() {
                                    match child_forms {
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
                                                            .eq(&child_field_id.to_lowercase())
                                                    });
                                                found_field.is_some()
                                            });
                                            if let Some(child_form) = found_form {
                                                let transactionResult = executeAsync(
                                                    &expression,
                                                    &[
                                                        child_form.form_id.as_ref().unwrap(), // child form id
                                                        child_field_id, // child field
                                                        &field_option.option, // option name
                                                        &"true".to_string(), // value
                                                        &userId.to_string(),
                                                    ],
                                                    transaction
                                                ).await?;
                                                affectedRows += transactionResult.rows_affected();
                                            }
                                        }
                                        None => {}
                                    }
                                }
                            }
                            let values = match opt_values.off.as_ref() {
                                Some(v) => Some(v.clone()),
                                None => None,
                            };
                            if let Some(off) = values {
                                for child_field_id in off.iter() {
                                    match child_forms {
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
                                                            .eq(&child_field_id.to_lowercase())
                                                    });
                                                found_field.is_some()
                                            });
                                            if let Some(child_form) = found_form {
                                                let transactionResult = executeAsync(
                                                    &expression,
                                                    &[
                                                        child_form.form_id.as_ref().unwrap(), // child form id
                                                        child_field_id, // child field
                                                        &field_option.option, // option name
                                                        &"false".to_string(), // value
                                                        &userId.to_string(),
                                                    ],
                                                    transaction
                                                ).await?;
                                                affectedRows += transactionResult.rows_affected();
                                            }
                                        }
                                        None => {}
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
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
            let option_type = field_option.option
                .to_uppercase()
                .parse::<KindOfOptionType>()
                .map_err(|_| WeldsError::ActionCanceled)?;

            match option_type {
                | KindOfOptionType::UNIQUE_FIELDVALUE
                | KindOfOptionType::REQUIRED_FIELD
                | KindOfOptionType::SINGLE_CHILD_FORMVALUE => {
                    let transactionResult = executeAsync(
                        &expression,
                        &[
                            &formId.to_string(), // form
                            &fieldId.to_string(), // field
                            &field_option.option, // option name
                        ],
                        transaction
                    ).await?;
                    affectedRows += transactionResult.rows_affected();
                }
                KindOfOptionType::CHILD_FORMVALUE_LABEL => {
                    match field_option.value.as_ref() {
                        Some(opt_values) => {
                            let values = match opt_values.on.as_ref() {
                                Some(v) => Some(v.clone()),
                                None => None,
                            };
                            if let Some(on) = values {
                                for child_field_id in on.iter() {
                                    match child_forms {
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
                                                            .eq(&child_field_id.to_lowercase())
                                                    });
                                                found_field.is_some()
                                            });
                                            if let Some(child_form) = found_form {
                                                let transactionResult = executeAsync(
                                                    &expression,
                                                    &[
                                                        child_form.form_id.as_ref().unwrap(), // child form id
                                                        child_field_id, // child field
                                                        &field_option.option, // option name
                                                    ],
                                                    transaction
                                                ).await?;
                                                affectedRows += transactionResult.rows_affected();
                                            }
                                        }
                                        None => {}
                                    }
                                }
                            }
                            let values = match opt_values.off.as_ref() {
                                Some(v) => Some(v.clone()),
                                None => None,
                            };
                            if let Some(off) = values {
                                for child_field_id in off.iter() {
                                    match child_forms {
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
                                                            .eq(&child_field_id.to_lowercase())
                                                    });
                                                found_field.is_some()
                                            });
                                            if let Some(child_form) = found_form {
                                                let transactionResult = executeAsync(
                                                    &expression,
                                                    &[
                                                        child_form.form_id.as_ref().unwrap(), // child form id
                                                        child_field_id, // child field
                                                        &field_option.option, // option name
                                                    ],
                                                    transaction
                                                ).await?;
                                                affectedRows += transactionResult.rows_affected();
                                            }
                                        }
                                        None => {}
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    Ok(affectedRows)
}
