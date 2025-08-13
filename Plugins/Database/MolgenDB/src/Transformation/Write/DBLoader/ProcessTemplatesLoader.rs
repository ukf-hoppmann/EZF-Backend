/// Loads process templates into the database for a given user, using provided SQL expressions and a database transaction.
///
/// # Arguments
///
/// * `username` - The username of the user performing the operation.
/// * `expressions` - A vector of strings containing encoded SQL expressions and parameters.
/// * `transaction` - A reference to the database transaction client.
///
/// # Returns
///
/// Returns a `Result` containing the number of affected rows (`u64`) on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if:
/// - The user is not found in the database.
/// - Any of the SQL expressions fail to execute.
/// - The provided JSON cannot be decoded or deserialized.
/// - Any insert operation fails.
///
/// # Workflow
///
/// 1. Fetches the user from the database using the provided username.
/// 2. Parses and prepares SQL expressions for inserting processes, forms, fields, enum options, and form fields.
/// 3. Decodes and deserializes the process templates from a base64-encoded JSON string.
/// 4. Iteratively inserts processes, forms, fields, and related data into the database, updating the number of affected rows.
/// 5. Returns the total number of affected rows.
///
/// # Example
///
/// ```rust
/// let affected_rows = LoadProcessTemplates("username", &expressions, &transaction).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{
        users::DBUser,
        KindOfFieldType,
        Scheme::{
            FieldIdByFieldNameResultData, FormIdByFormNameResultData,
            ProcessIdByProcessNameResultData,
        },
    },
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::Data::{FormCore::Form, ProcessCore::Process};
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
        let processName = &process.process_name;

        let expression =
            GetQueryExpression(&QueryType::QueryProcessIdByProcessNameResultData.to_string())
                .unwrap();
        let mut processes = fetchDataAsync::<ProcessIdByProcessNameResultData>(
            &expression,
            &[processName],
            transaction,
        )
        .await?;

        if processes.is_empty() {
            let transactionResult =
                executeAsync(insertProcessExpression, &[processName, userId], transaction).await?;
            *affectedRows += transactionResult.rows_affected();

            processes = fetchDataAsync::<ProcessIdByProcessNameResultData>(
                &expression,
                &[processName],
                transaction,
            )
            .await?;
        }

        if !processes.is_empty() {
            process.process_id = Some(processes.first().unwrap().id.clone());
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
        } else {
            return Err(WeldsError::InsertFailed(format!(
                "- Process '{}' not found",
                processName
            )));
        }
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
            form.form_id = Some(uuid::Uuid::new_v4().to_string());
            let transactionResult = executeAsync(
                insertFormExpression,
                &[
                    form.form_id.as_ref().unwrap(),
                    formName,
                    form.form_label.as_ref().unwrap(),
                    userId,
                    &active,
                ],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        } else {
            form.form_id = Some(forms.first().unwrap().id.clone());
            let transactionResult = executeAsync(
                insertFormExpression,
                &[
                    form.form_id.as_ref().unwrap(),
                    formName,
                    form.form_label.as_ref().unwrap(),
                    userId,
                    &active,
                ],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        }

        let formId = form.form_id.as_ref().unwrap();
        let formPosition = form.form_position;
        let transactionResult = executeAsync(
            insertProcessFormsExpression,
            &[&process.process_id, formId, &formPosition, userId],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();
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
        let expression =
            GetWriteExpression(&WriteToDBType::ActivateProcessForms.to_string()).unwrap();
        let transactionResult = executeAsync(
            &expression,
            &[&form.form_id, &process.process_id, &0, &1],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();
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
    let mut enumValues: Option<Vec<String>> = None;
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
        if field.enum_values.is_some() {
            enumValues = field.enum_values.clone();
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
            field.field_id = Some(uuid::Uuid::new_v4().to_string());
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
                    &active, // active
                ],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        } else {
            field.field_id = Some(fields.first().unwrap().id.clone());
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
        }

        let fieldEnumTypeResult = fieldType.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    if let Some(enums) = enumValues.as_ref() {
                        let mut enumPosition = 0;
                        for enumOption in enums.into_iter() {
                            let transactionResult = executeAsync(
                                insertEnumOptionExpression,
                                &[fieldId, enumOption, &enumPosition, userId],
                                transaction,
                            )
                            .await?;
                            *affectedRows += transactionResult.rows_affected();
                            enumPosition += 1;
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
