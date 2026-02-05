/// Loads process templates into the database for a given user.
///
/// This function decodes a base64-encoded JSON string containing process templates,
/// parses it into Rust structures, and inserts or updates the corresponding records
/// in the database. It uses a set of SQL expressions provided in the `expressions`
/// vector to perform the necessary database operations within a transaction.
///
/// # Arguments
///
/// * `username` - The name of the user performing the operation. Used to fetch the user ID.
/// * `expressions` - A vector of strings containing SQL write expressions, encoded as
///   `WriteToDBType` variants, used for inserting forms, processes, fields, etc.
/// * `transaction` - A reference to the database client/transaction to use for all operations.
///
/// # Returns
///
/// Returns the total number of affected rows as a `u64` on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if:
/// - The user is not found in the database.
/// - The base64 decoding or JSON parsing fails.
/// - Any of the database operations fail.
///
/// # Example
///
/// ```rust
/// let affected_rows = LoadProcessTemplates("alice", &expressions, &transaction).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{
        users::DBUser,
        KindOfFieldType,
        Scheme::{
            EnumOptionsResultData, FieldIdByFieldNameResultData, FormIdByFormNameResultData,
            ProcessformByIdResultData,
        },
    },
    Transformation::Write::DBImport::ProcessDataset::InsertOrUpdateProcess,
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::Data::{FieldCore::EnumOption, FormCore::Form, ProcessCore::Process};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

type Root = Vec<Process>;

async fn InsertTemplates(
    processes: &mut Vec<Process>,
    userId: &String,
    affectedRows: &mut u64,
    insertProcessExpression: &str,
    insertFormExpression: &str,
    insertProcessFormsExpression: &str,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFormFieldExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    for process in processes.iter_mut() {
        InsertOrUpdateProcess(
            process,
            userId,
            affectedRows,
            insertProcessExpression,
            transaction,
        )
        .await?;

        InsertForms(
            process,
            userId,
            affectedRows,
            insertFormExpression,
            insertProcessFormsExpression,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFormFieldExpression,
            transaction,
        )
        .await?;
    }

    Ok(*affectedRows)
}

async fn InsertForms(
    process: &mut Process,
    userId: &String,
    affectedRows: &mut u64,
    insertFormExpression: &str,
    insertProcessFormsExpression: &str,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFormFieldExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let processId = process.process_id.as_mut().unwrap();
    for form in process.forms.as_mut().unwrap().iter_mut() {
        let ref formName = form.form_name;
        if form.form_label.is_none() {
            form.form_label = Some(formName.clone());
        }

        let active = (form.active.is_none() || form.active.unwrap()) as i32;

        let expression =
            GetQueryExpression(&QueryType::QueryFormIdByFormNameResultData.to_string()).unwrap();
        let forms =
            fetchDataAsync::<FormIdByFormNameResultData>(&expression, &[formName], transaction)
                .await?;

        if forms.is_empty() {
            if form.form_id.is_none() {
                form.form_id = Some(uuid::Uuid::new_v4().to_string());
            }
        } else {
            form.form_id = Some(forms.first().unwrap().id.clone());
        }

        let formId = form.form_id.as_ref().unwrap();
        let formPosition = form.form_position;

        let transactionResult = executeAsync(
            insertFormExpression,
            &[
                formId,
                formName,
                form.form_label.as_ref().unwrap(),
                userId,
                &active,
            ],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        let processformexpression =
            GetQueryExpression(&QueryType::QueryProcessFormByIdResultData.to_string()).unwrap();
        let processform = fetchDataAsync::<ProcessformByIdResultData>(
            &processformexpression,
            &[processId, formId, &formPosition],
            transaction,
        )
        .await?;

        if processform.is_empty() {
            let transactionResult = executeAsync(
                insertProcessFormsExpression,
                &[processId, formId, &formPosition, userId],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        }

        // let transactionResult = executeAsync(
        //     insertProcessFormsExpression,
        //     &[processId, formId, &formPosition, userId],
        //     transaction,
        // )
        // .await?;
        // *affectedRows += transactionResult.rows_affected();

        InsertFields(
            form,
            userId,
            affectedRows,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFormFieldExpression,
            transaction,
        )
        .await?;
    }

    Ok(*affectedRows)
}

async fn InsertFields(
    form: &mut Form,
    userId: &String,
    affectedRows: &mut u64,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFormFieldExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut fieldPosition = 0;
    let mut fieldMandatory: bool = false;
    let mut enumOptions: Option<Vec<EnumOption>> = None;
    let formId = form.form_id.as_ref().unwrap();

    for field in form.form_fields.as_mut().unwrap().iter_mut() {
        let fieldId;
        let fieldName = field.field_name.clone();

        let mut fieldLabel = field.field_label.clone();
        if fieldLabel.is_none() {
            fieldLabel = Some(fieldName.clone());
        }

        let fieldType = field.field_type.clone();
        let mut fieldAbbreviation = uuid::Uuid::new_v4().to_string();

        if field.field_abbreviation.is_some() {
            fieldAbbreviation = field.field_abbreviation.as_ref().unwrap().clone();
        }
        if field.enum_options.is_some() {
            enumOptions = field.enum_options.clone();
            // GKO for compatbility fill enum_values as well
            field.enum_values = Some(
                enumOptions
                    .as_ref()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .map(|s| s.1.option.clone())
                    .collect::<Vec<String>>(),
            );
        }
        if field.field_mandatory.is_some() {
            fieldMandatory = field.field_mandatory.unwrap();
        }

        let active = (field.active.is_none() || field.active.unwrap()) as i32;

        let expression =
            GetQueryExpression(&QueryType::QueryFieldIdByFieldNameResultData.to_string()).unwrap();
        let fields = fetchDataAsync::<FieldIdByFieldNameResultData>(
            &expression,
            &[&fieldName, &fieldType],
            transaction,
        )
        .await?;

        if fields.is_empty() {
            if field.field_id.is_none() {
                field.field_id = Some(uuid::Uuid::new_v4().to_string());
            }
        } else {
            field.field_id = Some(fields.first().unwrap().id.clone());
        }

        fieldId = field.field_id.as_ref().unwrap();
        let transactionResult = executeAsync(
            insertFieldExpression,
            &[
                fieldId,
                &fieldName,
                fieldLabel.as_ref().unwrap(),
                &fieldAbbreviation,
                &fieldType,
                userId,
                &active,
            ],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        let fieldEnumTypeResult = fieldType.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    if let Some(enums) = enumOptions.as_ref() {
                        let expression =
                            GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string())
                                .unwrap();
                        let optionResult = fetchDataAsync::<EnumOptionsResultData>(
                            &expression,
                            &[fieldId, formId],
                            transaction,
                        )
                        .await?;

                        for enumOption in enums.into_iter() {
                            let enumOptionId;
                            let foundEnumOptionId = optionResult
                                .iter()
                                .find(|s| s.enum_option.eq(&enumOption.option));
                            if foundEnumOptionId.is_none() {
                                if enumOption.id.is_none() {
                                    enumOptionId = Some(uuid::Uuid::new_v4().to_string());
                                } else {
                                    enumOptionId = enumOption.id.clone();
                                }
                            } else {
                                enumOptionId = Some(foundEnumOptionId.unwrap().id.clone());
                            }

                            let transactionResult = executeAsync(
                                insertEnumOptionExpression,
                                &[
                                    enumOptionId.as_ref().unwrap(),
                                    fieldId,
                                    &enumOption.option,
                                    enumOption.position.as_ref().unwrap(),
                                    userId,
                                ],
                                transaction,
                            )
                            .await?;
                            *affectedRows += transactionResult.rows_affected();
                        }
                    }
                }
                _ => {}
            }
        }

        let transactionResult = executeAsync(
            insertFormFieldExpression,
            &[formId, fieldId, &fieldMandatory, &fieldPosition, userId],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();
        fieldPosition += 1;
    }

    Ok(*affectedRows)
}

pub(crate) async fn LoadProcessTemplates(
    username: &str,
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).unwrap();
    let user =
        fetchDataAsync::<DBUser>(&userExpression, &[&username.to_string()], transaction).await?;

    if user.is_empty() {
        return Err(WeldsError::InsertFailed(format!(
            "- '{}' not found",
            username
        )));
    }

    let ref mut affectedRows = 0;
    let ref mut insertFormExpression = String::default();
    let ref mut insertFieldExpression = String::default();
    let ref mut insertProcessExpression = String::default();
    let ref mut insertEnumOptionExpression = String::default();
    let ref mut insertFormFieldExpression = String::default();
    let ref mut insertProcessFormsExpression = String::default();

    let ref userId = user.first().unwrap().id;
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertForm => {
                    *insertFormExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertProcess => {
                    *insertProcessExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertField => {
                    *insertFieldExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertEnumOption => {
                    *insertEnumOptionExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertFormField => {
                    *insertFormFieldExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertProcessForms => {
                    *insertProcessFormsExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let param = first.0.trim().to_string();
    let encodedJson = general_purpose::STANDARD.decode(&param);
    if let Ok(decodedJson) = encodedJson {
        let json = String::from_utf8(decodedJson).unwrap();
        let mut rootResult = serde_json::from_str::<Root>(&json);
        if let Ok(processes) = rootResult.as_mut() {
            InsertTemplates(
                processes,
                userId,
                affectedRows,
                insertProcessExpression,
                insertFormExpression,
                insertProcessFormsExpression,
                insertFieldExpression,
                insertEnumOptionExpression,
                insertFormFieldExpression,
                transaction,
            )
            .await?;
        } else if let Err(e) = rootResult {
            return Err(WeldsError::InsertFailed(format!("- {}", e)));
        }
    }

    Ok(*affectedRows)
}
