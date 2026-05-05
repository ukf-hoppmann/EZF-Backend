/// Inserts or updates a recursive form structure and its values in the database.
///
/// This function handles the insertion or update of a form and its related fields and values,
/// supporting recursive (nested) form structures. It performs the following steps:
/// - Loads the user ID for the given username.
/// - Parses the provided SQL expressions and parameters.
/// - Loads the necessary SQL write expressions for form structure and value operations.
/// - Parses the recursive form request, including decoding and deserializing the form JSON.
/// - Loads the recursive form context, resolving parent form and value IDs as needed.
/// - Inserts or updates form fields and values using the provided SQL expressions.
/// - Updates the repository with the persisted form data.
///
/// # Arguments
/// * `username` - The name of the user performing the operation.
/// * `expressions` - A slice of SQL expression strings, containing parameters and script names.
/// * `repository` - A mutable reference to the persistence repository for storing results.
/// * `transaction` - The database transaction context.
///
/// # Returns
/// Returns the number of affected rows on success, or a `WeldsError` on failure.
///
/// # Errors
/// Returns an error if any of the following occur:
/// - User cannot be found.
/// - Required SQL expressions are missing.
/// - Parameters are invalid or missing.
/// - Form JSON cannot be decoded or deserialized.
/// - Database operations fail.
///
/// # Example
/// ```ignore
/// let affected_rows = insert_or_update_recursive_form(
///     "username",
///     &expressions,
///     &mut repository,
///     transaction
/// ).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{ GetQueryExpression, GetWriteExpression },
    InternalData::{
        Scheme::{ FieldIdResultData, FormIdResultData, FormValueIdResultData },
        users::DBUser,
    },
    Transformation::Write::DBImport::{
        ProcessDataset::{ insert_fields, insert_values },
        ValueContext,
    },
};
use base64::{ engine::general_purpose, Engine };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{ FormCore::Form, PersistCore::PersistData },
    Repositories::PersistDataRepository::PersistDataRepository,
};
use Infrastructure::Datasource::{ QueryType, WriteToDBType };
use welds::{ Client, WeldsError };

#[derive(Debug, Default)]
struct RecursiveFormValueWriteExpressions {
    insert_process_values: String,
    update_process_values: String,
    insert_form_values: String,
    update_form_values: String,
    insert_form_form_values: String,
    update_form_form_values: String,
}

#[derive(Debug)]
struct RecursiveFormStructureWriteExpressions {
    insert_form: String,
    insert_field: String,
    insert_enum_option: String,
    insert_field_option: String,
    insert_form_field: String,
    insert_form_form_fields: String,
    update_form_form_fields: String,
}

#[derive(Debug)]
struct RecursiveFormRequest {
    process_value_id: String,
    patient_id: String,
    form: Form,
}

struct RecursiveFormContext {
    parent_form_id: String,
    parent_form_value_id: String,
    pivot_field_id: Option<String>,
}

pub(crate) async fn insert_or_update_recursive_form(
    username: &str,
    expressions: &[String],
    repository: &mut PersistDataRepository,
    transaction: &dyn Client
) -> Result<u64, WeldsError> {
    let user_id = load_user_id(username, transaction).await?;

    let raw_expression = expressions.first().map(String::as_str).ok_or(WeldsError::RowNowFound)?;

    let (raw_params, raw_script_list) = raw_expression
        .split_once(':')
        .ok_or(WeldsError::RowNowFound)?;

    let _value_write_expressions =
        RecursiveFormValueWriteExpressions::from_script_list(raw_script_list)?;

    let structure_write_expressions = RecursiveFormStructureWriteExpressions::load()?;

    let mut request = parse_recursive_form_request(raw_params)?;

    let mut affected_rows = 0;
    let loading = false;

    let form_context = load_recursive_form_context(
        &request.form,
        &request.patient_id,
        &request.process_value_id,
        transaction
    ).await?;

    insert_fields(
        loading,
        &mut request.form,
        &user_id,
        &mut affected_rows,
        &request.patient_id,
        &request.process_value_id,
        &form_context.parent_form_value_id,
        &structure_write_expressions.insert_form,
        &structure_write_expressions.insert_field,
        &structure_write_expressions.insert_enum_option,
        &structure_write_expressions.insert_field_option,
        &structure_write_expressions.insert_form_field,
        &structure_write_expressions.insert_form_form_fields,
        &structure_write_expressions.update_form_form_fields,
        transaction
    ).await?;

    let child_form_value_id = request.form.child_form_value_id.clone();

    let mut value_context = ValueContext {
        user_id: &user_id,
        patient_id: &request.patient_id,
        process_value_id: &request.process_value_id,
        form_value_id: &form_context.parent_form_value_id,
        child_form_value_id: child_form_value_id.as_ref(),
        affected_rows: &mut affected_rows,
        transaction,
    };

    let parent_form_id = Some(form_context.parent_form_id);

    insert_values(
        loading,
        &request.form,
        parent_form_id.as_ref(),
        form_context.pivot_field_id.as_ref(),
        &mut value_context
    ).await?;

    repository.persistence = Some(
        Box::new(PersistData {
            data: Some(Box::new(request.form)),
            error: None,
        })
    );

    Ok(affected_rows)
}

async fn load_user_id(username: &str, transaction: &dyn Client) -> Result<String, WeldsError> {
    let user_expression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).ok_or_else(
        || {
            WeldsError::InsertFailed("SQL query expression 'QueryUserByName' not found".to_string())
        }
    )?;

    let users = fetchDataAsync::<DBUser>(
        &user_expression,
        &[&username.to_string()],
        transaction
    ).await?;

    users
        .first()
        .map(|user| user.id.clone())
        .ok_or_else(|| { WeldsError::InsertFailed(format!("User '{}' not found", username)) })
}

impl RecursiveFormValueWriteExpressions {
    fn from_script_list(raw_script_list: &str) -> Result<Self, WeldsError> {
        let mut expressions = Self::default();

        for script_name in raw_script_list
            .split(':')
            .map(str::trim)
            .filter(|value| !value.is_empty()) {
            let Ok(write_type) = script_name.parse::<WriteToDBType>() else {
                continue;
            };

            let sql = GetWriteExpression(script_name).ok_or_else(|| {
                WeldsError::InsertFailed(
                    format!("SQL write expression '{}' not found", script_name)
                )
            })?;

            match write_type {
                WriteToDBType::InsertProcessValues => {
                    expressions.insert_process_values = sql;
                }
                WriteToDBType::UpdateProcessValues => {
                    expressions.update_process_values = sql;
                }
                WriteToDBType::InsertFormValues => {
                    expressions.insert_form_values = sql;
                }
                WriteToDBType::UpdateFormValues => {
                    expressions.update_form_values = sql;
                }
                WriteToDBType::InsertFormFormValues => {
                    expressions.insert_form_form_values = sql;
                }
                WriteToDBType::UpdateFormFormValues => {
                    expressions.update_form_form_values = sql;
                }
                unsupported => {
                    return Err(
                        WeldsError::InsertFailed(
                            format!("Unsupported write operation: {:?}", unsupported)
                        )
                    );
                }
            }
        }

        Ok(expressions)
    }
}

impl RecursiveFormStructureWriteExpressions {
    fn load() -> Result<Self, WeldsError> {
        Ok(Self {
            insert_form: load_write_expression(WriteToDBType::InsertForm)?,
            insert_field: load_write_expression(WriteToDBType::InsertField)?,
            insert_enum_option: load_write_expression(WriteToDBType::InsertEnumOption)?,
            insert_field_option: load_write_expression(WriteToDBType::InsertFieldOption)?,
            insert_form_field: load_write_expression(WriteToDBType::InsertFormField)?,
            insert_form_form_fields: load_write_expression(WriteToDBType::InsertFormFormFields)?,
            update_form_form_fields: load_write_expression(WriteToDBType::UpdateFormFormFields)?,
        })
    }
}

fn load_write_expression(write_type: WriteToDBType) -> Result<String, WeldsError> {
    let name = write_type.to_string();

    GetWriteExpression(&name).ok_or_else(|| {
        WeldsError::InsertFailed(format!("SQL write expression '{}' not found", name))
    })
}

fn parse_recursive_form_request(raw_params: &str) -> Result<RecursiveFormRequest, WeldsError> {
    let params: Vec<&str> = raw_params.split(';').map(str::trim).collect();

    if params.len() != 5 {
        return Err(WeldsError::RowNowFound);
    }

    let process_value_id = required_param(params[1], "process_value_id")?.to_lowercase();

    let patient_id = required_param(params[2], "patient_id")?.to_lowercase();

    let decoded_json = general_purpose::STANDARD
        .decode(params[4])
        .map_err(|err| {
            WeldsError::InsertFailed(format!("Failed to decode base64 form JSON: {}", err))
        })?;

    let json = String::from_utf8(decoded_json).map_err(|err| {
        WeldsError::InsertFailed(format!("Decoded form JSON is not valid UTF-8: {}", err))
    })?;

    let form = serde_json
        ::from_str::<Form>(&json)
        .map_err(|err| {
            WeldsError::InsertFailed(format!("Failed to deserialize form JSON: {}", err))
        })?;

    Ok(RecursiveFormRequest {
        process_value_id,
        patient_id,
        form,
    })
}

async fn load_recursive_form_context(
    form: &Form,
    patient_id: &str,
    process_value_id: &str,
    transaction: &dyn Client
) -> Result<RecursiveFormContext, WeldsError> {
    let parent_form_value_id = form.parent_form_value_id
        .as_ref()
        .ok_or_else(|| {
            WeldsError::InsertFailed("Recursive form is missing parent_form_value_id".to_string())
        })?
        .clone();

    let form_id = form.form_id
        .as_ref()
        .ok_or_else(|| {
            WeldsError::InsertFailed("Recursive form is missing form_id".to_string())
        })?
        .clone();

    let parent_form_id = load_parent_form_id_by_form_value_id(
        &parent_form_value_id,
        transaction
    ).await?;

    let resolved_parent_form_value_id = load_form_value_id(
        patient_id,
        process_value_id,
        &parent_form_id,
        transaction
    ).await?.unwrap_or(parent_form_value_id);

    let pivot_field_id = load_pivot_field_id_by_child_form_id(&form_id, transaction).await?;

    Ok(RecursiveFormContext {
        parent_form_id,
        parent_form_value_id: resolved_parent_form_value_id,
        pivot_field_id,
    })
}

async fn load_parent_form_id_by_form_value_id(
    parent_form_value_id: &str,
    transaction: &dyn Client
) -> Result<String, WeldsError> {
    let expression = GetQueryExpression(
        &QueryType::QueryFormIdByFormValueIdResultData.to_string()
    ).ok_or_else(|| {
        WeldsError::InsertFailed(
            "SQL query expression 'QueryFormIdByFormValueIdResultData' not found".to_string()
        )
    })?;

    let rows = fetchDataAsync::<FormIdResultData>(
        &expression,
        &[&parent_form_value_id.to_string()],
        transaction
    ).await?;

    rows.first()
        .map(|row| row.formId.clone())
        .ok_or(WeldsError::RowNowFound)
}

async fn load_form_value_id(
    patient_id: &str,
    process_value_id: &str,
    parent_form_id: &str,
    transaction: &dyn Client
) -> Result<Option<String>, WeldsError> {
    let expression = GetQueryExpression(
        &QueryType::QueryFormValueIdResultData.to_string()
    ).ok_or_else(|| {
        WeldsError::InsertFailed(
            "SQL query expression 'QueryFormValueIdResultData' not found".to_string()
        )
    })?;

    let rows = fetchDataAsync::<FormValueIdResultData>(
        &expression,
        &[&patient_id.to_string(), &process_value_id.to_string(), &parent_form_id.to_string()],
        transaction
    ).await?;

    Ok(rows.first().map(|row| row.id.clone()))
}

async fn load_pivot_field_id_by_child_form_id(
    child_form_id: &str,
    transaction: &dyn Client
) -> Result<Option<String>, WeldsError> {
    let expression = GetQueryExpression(
        &QueryType::QueryFieldIdByChildFormIdResultData.to_string()
    ).ok_or_else(|| {
        WeldsError::InsertFailed(
            "SQL query expression 'QueryFieldIdByChildFormIdResultData' not found".to_string()
        )
    })?;

    let rows = fetchDataAsync::<FieldIdResultData>(
        &expression,
        &[&child_form_id.to_string()],
        transaction
    ).await?;

    Ok(rows.first().map(|row| row.fieldId.clone()))
}

fn required_param<'a>(value: &'a str, name: &str) -> Result<&'a str, WeldsError> {
    if value.is_empty() {
        return Err(WeldsError::InsertFailed(format!("Missing required parameter '{}'", name)));
    }

    Ok(value)
}

#[allow(non_snake_case)]
pub(crate) async fn InsertOrUpdateRecursiveForm(
    username: &str,
    expressions: &Vec<String>,
    repository: &mut Box<PersistDataRepository>,
    transaction: &dyn Client
) -> Result<u64, WeldsError> {
    insert_or_update_recursive_form(
        username,
        expressions.as_slice(),
        repository.as_mut(),
        transaction
    ).await
}
