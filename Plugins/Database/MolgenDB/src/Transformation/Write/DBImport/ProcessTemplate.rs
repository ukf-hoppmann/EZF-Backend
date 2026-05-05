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
    DataAccess::SqlScripts::{ GetQueryExpression, GetWriteExpression },
    InternalData::{
        KindOfFieldType,
        Scheme::{ FieldIdResultData, FormIdResultData, ProcessformByIdResultData },
        users::DBUser,
    },
    Transformation::Write::DBImport::{
        ProcessDataset::insert_or_update_process,
        insert_form_form_fields,
    },
};
use base64::{ engine::general_purpose, Engine };
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::{ executeAsync, fetchDataAsync };
use Entities::Data::{
    FieldCore::{ EnumOption, FieldOption },
    FormCore::Form,
    ProcessCore::Process,
};
use Infrastructure::Datasource::{ QueryType, WriteToDBType };

type Root = Vec<Process>;

#[allow(unused)]
struct InsertExpressions {
    insert_form: String,
    insert_field: String,
    insert_process: String,
    insert_enum_option: String,
    insert_field_option: String,
    insert_form_field: String,
    insert_process_forms: String,
    insert_form_form_fields: String,
    update_form_form_fields: String,
}

fn require_expression(name: &str, value: Option<String>) -> Result<String, WeldsError> {
    value.ok_or_else(|| WeldsError::InsertFailed(format!("- missing SQL expression for {}", name)))
}

fn parse_insert_expressions(
    expressions: &[String]
) -> Result<(String, InsertExpressions), WeldsError> {
    let first = expressions
        .first()
        .and_then(|s| s.split_once(':'))
        .ok_or_else(|| WeldsError::InsertFailed("- invalid expressions payload".to_string()))?;

    let encoded_json = first.0.trim().to_string();
    let sql_scripts: Vec<_> = first.1.split(':').collect();

    let mut insert_form = None;
    let mut insert_field = None;
    let mut insert_process = None;
    let mut insert_enum_option = None;
    let mut insert_field_option = None;
    let mut insert_form_field = None;
    let mut insert_process_forms = None;
    let mut insert_form_form_fields = None;
    let mut update_form_form_fields = None;

    for expression in sql_scripts {
        if let Ok(expr) = expression.parse::<WriteToDBType>() {
            let sql = GetWriteExpression(expression).ok_or_else(|| {
                WeldsError::InsertFailed(format!("- GetWriteExpression failed for {}", expression))
            })?;

            match expr {
                WriteToDBType::InsertForm => {
                    insert_form = Some(sql);
                }
                WriteToDBType::InsertProcess => {
                    insert_process = Some(sql);
                }
                WriteToDBType::InsertField => {
                    insert_field = Some(sql);
                }
                WriteToDBType::InsertEnumOption => {
                    insert_enum_option = Some(sql);
                }
                WriteToDBType::InsertFieldOption => {
                    insert_field_option = Some(sql);
                }
                WriteToDBType::InsertFormField => {
                    insert_form_field = Some(sql);
                }
                WriteToDBType::InsertProcessForms => {
                    insert_process_forms = Some(sql);
                }
                WriteToDBType::InsertFormFormFields => {
                    insert_form_form_fields = Some(sql);
                }
                WriteToDBType::UpdateFormFormFields => {
                    update_form_form_fields = Some(sql);
                }

                _ => {}
            }
        }
    }

    let parsed = InsertExpressions {
        insert_form: require_expression("InsertForm", insert_form)?,
        insert_field: require_expression("InsertField", insert_field)?,
        insert_process: require_expression("InsertProcess", insert_process)?,
        insert_enum_option: require_expression("InsertEnumOption", insert_enum_option)?,
        insert_field_option: require_expression("InsertFieldOption", insert_field_option)?,
        insert_form_field: require_expression("InsertFormField", insert_form_field)?,
        insert_process_forms: require_expression("InsertProcessForms", insert_process_forms)?,
        insert_form_form_fields: require_expression(
            "InsertFormFormFields",
            insert_form_form_fields
        )?,
        update_form_form_fields: require_expression(
            "UpdateFormFormFields",
            update_form_form_fields
        )?,
    };

    Ok((encoded_json, parsed))
}

fn get_query_expression(query_type: QueryType) -> Result<String, WeldsError> {
    GetQueryExpression(&query_type.to_string()).ok_or_else(|| {
        WeldsError::InsertFailed(format!("- missing query expression for {}", query_type))
    })
}

async fn upsert_form(
    form: &mut Form,
    user_id: &str,
    affected_rows: &mut u64,
    insert_form_expression: &str,
    transaction: &dyn Client
) -> anyhow::Result<String, WeldsError> {
    let form_name = form.form_name.clone();
    let form_label = form.form_label.get_or_insert_with(|| form_name.clone()).clone();
    let active = *form.active.get_or_insert(true);

    let expression = get_query_expression(QueryType::QueryFormIdByFormNameResultData)?;
    let forms = fetchDataAsync::<FormIdResultData>(&expression, &[&form_name], transaction).await?;

    let form_id = if let Some(existing) = forms.first() {
        existing.formId.clone()
    } else {
        form.form_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
    };

    form.form_id = Some(form_id.clone());

    let transaction_result = executeAsync(
        insert_form_expression,
        &[&form_id, &form_name, &form_label, &active, &user_id.to_string()],
        transaction
    ).await?;
    *affected_rows += transaction_result.rows_affected();

    Ok(form_id)
}

async fn insert_templates(
    processes: &mut Vec<Process>,
    user_id: &str,
    affected_rows: &mut u64,
    sql: &InsertExpressions,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    for process in processes.iter_mut() {
        insert_or_update_process(
            process,
            &user_id.to_string(),
            affected_rows,
            &sql.insert_process,
            transaction
        ).await?;

        insert_forms_for_process(process, user_id, affected_rows, sql, transaction).await?;
    }

    Ok(*affected_rows)
}

async fn insert_child_forms(
    field_id: &str,
    forms: &mut Vec<Form>,
    user_id: &str,
    affected_rows: &mut u64,
    sql: &InsertExpressions,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    // for form in forms.iter_mut() {
    //     if let Some(form_id) = form.form_id.as_ref() {
    //         update_form_form_fields(
    //             field_id,
    //             form_id,
    //             affected_rows,
    //             &sql.update_form_form_fields,
    //             transaction
    //         ).await?;
    //     }
    // }

    for form in forms.iter_mut() {
        upsert_form(form, user_id, affected_rows, &sql.insert_form, transaction).await?;

        if let Some(form_id) = form.form_id.as_ref() {
            insert_form_form_fields(
                field_id,
                form_id,
                user_id,
                affected_rows,
                &sql.insert_form_form_fields,
                transaction
            ).await?;
        }

        insert_fields(form, user_id, affected_rows, sql, transaction).await?;
    }

    Ok(*affected_rows)
}

async fn insert_forms_for_process(
    process: &mut Process,
    user_id: &str,
    affected_rows: &mut u64,
    sql: &InsertExpressions,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let process_id = process.process_id
        .as_ref()
        .ok_or_else(|| WeldsError::InsertFailed("- missing process_id".to_string()))?
        .clone();

    let forms = process.forms
        .as_mut()
        .ok_or_else(|| {
            WeldsError::InsertFailed(format!("- process '{}' has no forms", process.process_name))
        })?;

    for form in forms.iter_mut() {
        let form_id = upsert_form(
            form,
            user_id,
            affected_rows,
            &sql.insert_form,
            transaction
        ).await?;

        let form_position = form.form_position;
        let processform_expression = get_query_expression(
            QueryType::QueryProcessFormByIdResultData
        )?;

        let processform = fetchDataAsync::<ProcessformByIdResultData>(
            &processform_expression,
            &[&process_id, &form_id, &form_position],
            transaction
        ).await?;

        let active = *form.active.get_or_insert(true);

        if processform.is_empty() {
            let transaction_result = executeAsync(
                &sql.insert_process_forms,
                &[&process_id, &form_id, &form_position, &active, &user_id.to_string()],
                transaction
            ).await?;
            *affected_rows += transaction_result.rows_affected();
        }

        insert_fields(form, user_id, affected_rows, sql, transaction).await?;
    }

    Ok(*affected_rows)
}

async fn insert_fields(
    form: &mut Form,
    user_id: &str,
    affected_rows: &mut u64,
    sql: &InsertExpressions,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let form_id = super::required_form_id(form)?.clone();

    if let Some(form_fields) = form.form_fields.as_mut() {
        for (field_position, field) in form_fields.iter_mut().enumerate() {
            let field_name = field.field_name.clone();
            let field_label = field.field_label.clone().unwrap_or_else(|| field_name.clone());
            let field_type = field.field_type.clone();
            let field_abbreviation = field.field_abbreviation
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

            let field_mandatory = field.field_mandatory.unwrap_or(false);
            let active = *field.active.get_or_insert(true);

            let mut enum_options: Option<Vec<EnumOption>> = field.enum_options.clone();
            let mut field_options: Option<Vec<FieldOption>> = field.field_options.clone();

            let expression = get_query_expression(QueryType::QueryFieldIdByFieldNameResultData)?;
            let fields = fetchDataAsync::<FieldIdResultData>(
                &expression,
                &[&field_name, &field_type],
                transaction
            ).await?;

            let field_id = if let Some(existing) = fields.first() {
                existing.fieldId.clone()
            } else {
                field.field_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
            };

            field.field_id = Some(field_id.clone());

            let transaction_result = executeAsync(
                &sql.insert_field,
                &[
                    &field_id,
                    &field_name,
                    &field_label,
                    &field_abbreviation,
                    &field_type,
                    &active,
                    &user_id.to_string(),
                ],
                transaction
            ).await?;
            *affected_rows += transaction_result.rows_affected();

            if let Ok(field_enum_type) = field_type.to_uppercase().parse::<KindOfFieldType>() {
                match field_enum_type {
                    KindOfFieldType::ENUM => {
                        *affected_rows += super::import_enum_options(
                            &sql.insert_enum_option,
                            &field_id,
                            &form_id,
                            &user_id.to_string(),
                            enum_options.as_mut(),
                            transaction
                        ).await?;
                    }
                    KindOfFieldType::FORM => {
                        *affected_rows += super::import_field_options(
                            &sql.insert_field_option,
                            &field_id,
                            &form_id,
                            &user_id.to_string(),
                            field_options.as_mut(),
                            transaction
                        ).await?;

                        if let Some(forms) = field.field_child_forms.as_mut() {
                            // indirekte Rekursion: insert_child_forms -> insert_fields -> insert_child_forms
                            Box::pin(
                                insert_child_forms(
                                    &field_id,
                                    forms,
                                    user_id,
                                    affected_rows,
                                    sql,
                                    transaction
                                )
                            ).await?;
                        }
                    }
                    _ => {}
                }
            }

            let field_position = field_position as i32;
            let transaction_result = executeAsync(
                &sql.insert_form_field,
                &[
                    &form_id,
                    &field_id,
                    &field_mandatory,
                    &field_position,
                    &active,
                    &user_id.to_string(),
                ],
                transaction
            ).await?;
            *affected_rows += transaction_result.rows_affected();
        }
    }

    Ok(*affected_rows)
}

pub(crate) async fn LoadProcessTemplates(
    username: &str,
    expressions: &[String],
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let user_expression = get_query_expression(QueryType::QueryUserByName)?;
    let users = fetchDataAsync::<DBUser>(
        &user_expression,
        &[&username.to_string()],
        transaction
    ).await?;

    let user_id = users
        .first()
        .map(|u| u.id.clone())
        .ok_or_else(|| WeldsError::InsertFailed(format!("- '{}' not found", username)))?;

    let (encoded_json, sql) = parse_insert_expressions(expressions)?;

    let decoded_json = general_purpose::STANDARD
        .decode(&encoded_json)
        .map_err(|e| WeldsError::InsertFailed(format!("- base64 decode failed: {}", e)))?;

    let json = String::from_utf8(decoded_json).map_err(|e|
        WeldsError::InsertFailed(format!("- utf8 decode failed: {}", e))
    )?;

    let mut processes: Root = serde_json
        ::from_str(&json)
        .map_err(|e| WeldsError::InsertFailed(format!("- {}", e)))?;

    let mut affected_rows = 0;

    insert_templates(&mut processes, &user_id, &mut affected_rows, &sql, transaction).await?;

    Ok(affected_rows)
}
