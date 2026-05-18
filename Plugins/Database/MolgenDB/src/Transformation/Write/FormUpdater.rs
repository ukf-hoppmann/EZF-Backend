/// Handles the insertion or update of a form and its associated values in the database.
///
/// This module provides functionality to insert or update form data, including process values and form values,
/// using dynamically provided SQL expressions. It supports transactional operations and ensures that all
/// required parameters are validated and processed correctly.
///
/// # Main Structures
///
/// - `FormWriteExpressions`: Holds SQL expressions for various insert and update operations related to forms and process values.
/// - `InsertOrUpdateFormRequest`: Represents the parsed request data required to insert or update a form.
///
/// # Main Functions
///
/// - `insert_or_update_form`: Asynchronously inserts or updates a form in the database, handling all related values and context.
/// - `load_user_id`: Loads the user ID for a given username from the database.
/// - `FormWriteExpressions::from_script_list`: Parses a colon-separated list of script names into a `FormWriteExpressions` struct.
/// - `parse_insert_or_update_form_request`: Parses and validates the raw parameters for an insert or update form request.
/// - `required_param`: Utility function to ensure a required parameter is present and non-empty.
/// - `InsertOrUpdateForm`: Public API function that wraps `insert_or_update_form` for external usage.
///
/// # Errors
///
/// Returns a `WeldsError` if any required parameter is missing, if SQL expressions are not found,
/// if user lookup fails, or if form deserialization fails.
///
/// # Usage
///
/// This module is intended to be used as part of a transactional workflow for persisting form data,
/// typically called from higher-level application logic that manages database transactions and repositories.
///
/// # Example
///
/// ```ignore
/// let affected_rows = InsertOrUpdateForm(
///     "username",
///     &expressions,
///     &mut repository,
///     transaction
/// ).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{ GetQueryExpression, GetWriteExpression },
    InternalData::users::DBUser,
    Transformation::Write::DBImport::{ ProcessDataset::insert_values, ValueContext },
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
struct FormWriteExpressions {
    insert_process_values: String,
    update_process_values: String,
    insert_form_values: String,
    update_form_values: String,
    insert_form_form_values: String,
    update_form_form_values: String,
}

#[derive(Debug)]
struct InsertOrUpdateFormRequest {
    is_new: bool,
    process_value_id: String,
    patient_id: String,
    process_id: String,
    form: Form,
}

pub(crate) async fn insert_or_update_form(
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

    let write_expressions = FormWriteExpressions::from_script_list(raw_script_list)?;
    let request = parse_insert_or_update_form_request(raw_params)?;

    let mut affected_rows = 0;
    let loading = false;

    let form_id = request.form.form_id
        .as_ref()
        .ok_or_else(|| { WeldsError::InsertFailed("Form does not contain a form_id".to_string()) })?
        .clone();

    let initial_created_at_by_process = None;
    let initial_created_at_by_form = request.form.initial_created_at.clone();

    let form_value_data = super::DBImport::fetch_form_value_data(
        request.is_new,
        loading,
        &mut affected_rows,
        &form_id,
        request.form.form_position,
        &user_id,
        &request.process_id,
        &request.patient_id,
        &request.process_value_id,
        initial_created_at_by_process,
        initial_created_at_by_form.as_ref(),
        &write_expressions.insert_form_values,
        &write_expressions.insert_process_values,
        &write_expressions.update_process_values,
        transaction
    ).await?;

    let form_value_id = request.form.parent_form_value_id
        .clone()
        .unwrap_or_else(|| { super::DBImport::fetch_form_value_id(&form_value_data) });

    let mut value_context = ValueContext {
        user_id: &user_id,
        patient_id: &request.patient_id,
        process_value_id: &request.process_value_id,
        form_value_id: &form_value_id,
        child_form_value_id: None,
        affected_rows: &mut affected_rows,
        transaction,
    };

    insert_values(loading, &request.form, None, None, &mut value_context).await?;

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

impl FormWriteExpressions {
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

fn parse_insert_or_update_form_request(
    raw_params: &str
) -> Result<InsertOrUpdateFormRequest, WeldsError> {
    let params: Vec<&str> = raw_params.split(';').map(str::trim).collect();

    if params.len() != 5 {
        return Err(WeldsError::RowNowFound);
    }

    let is_new = params[0]
        .parse::<bool>()
        .map_err(|err| {
            WeldsError::InsertFailed(format!("Invalid boolean value for 'new': {}", err))
        })?;

    let process_value_id = required_param(params[1], "process_value_id")?.to_lowercase();
    let patient_id = required_param(params[2], "patient_id")?.to_lowercase();
    let process_id = required_param(params[3], "process_id")?.to_lowercase();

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

    Ok(InsertOrUpdateFormRequest {
        is_new,
        process_value_id,
        patient_id,
        process_id,
        form,
    })
}

fn required_param<'a>(value: &'a str, name: &str) -> Result<&'a str, WeldsError> {
    if value.is_empty() {
        return Err(WeldsError::InsertFailed(format!("Missing required parameter '{}'", name)));
    }

    Ok(value)
}

#[allow(non_snake_case)]
pub(crate) async fn InsertOrUpdateForm(
    username: &str,
    expressions: &Vec<String>,
    repository: &mut Box<PersistDataRepository>,
    transaction: &dyn Client
) -> Result<u64, WeldsError> {
    insert_or_update_form(username, expressions.as_slice(), repository.as_mut(), transaction).await
}
