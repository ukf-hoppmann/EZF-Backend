/// Creates a list of forms associated with a given process ID, populating the repository with the result.
///
/// This function parses the provided expressions to extract query parameters and SQL script names,
/// builds the process data (optionally resolving by process value ID), fetches the associated forms
/// and their fields, and pushes the resulting process (with forms) into the repository.
///
/// # Arguments
///
/// * `processes` - A slice of `DbState<DBProcess>` representing available processes.
/// * `expressions` - A slice of `String` containing the query parameters and script names.
/// * `repository` - A mutable reference to the `CoreDataRepository` where the result will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// * `Result<(), WeldsError>` - Returns `Ok(())` if successful, or a `WeldsError` if an error occurs.
///
/// # Errors
///
/// Returns an error if:
/// - The expressions are malformed or missing required parameters.
/// - The required SQL query expressions cannot be found.
/// - The process or process value cannot be found in the database.
/// - Any database operation fails.
///
/// # Example
///
/// ```rust
/// let result = create_form_list_by_process_id(
///     &processes,
///     &expressions,
///     &mut repository,
///     connector
/// ).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        process::DBProcess,
        Scheme::{ FieldListResultData, FormListByProcessIdResultData, ProcessValueIdResultData },
    },
};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{ FieldCore::Field, FormCore::Form, ProcessCore::Process },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;
use serde_json::Value;
use welds::{ state::DbState, Client, WeldsError };

#[derive(Debug, Default)]
struct FormListRequest {
    process_value_id: String,
    process_id: String,
    include_inactives: bool,
    form_list_expression: String,
    field_list_expression: Option<String>,
}

pub(crate) async fn create_form_list_by_process_id(
    processes: &[DbState<DBProcess>],
    expressions: &[String],
    repository: &mut CoreDataRepository,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    let request = parse_form_list_request(expressions)?;

    let mut process = build_process(
        &request.process_value_id,
        &request.process_id,
        processes,
        connector
    ).await?;

    let process_id = process.process_id.as_ref().ok_or(WeldsError::RowNowFound)?.clone();

    let form_rows = fetchDataAsync::<FormListByProcessIdResultData>(
        &request.form_list_expression,
        &[&request.include_inactives, &process_id],
        connector
    ).await?;

    let forms = create_forms(
        request.field_list_expression.as_ref(),
        &form_rows,
        request.include_inactives,
        connector
    ).await?;

    process.forms = Some(forms);

    repository.molgenDbData.push(Box::new(process));

    Ok(())
}

fn parse_form_list_request(expressions: &[String]) -> Result<FormListRequest, WeldsError> {
    let raw_expression = expressions.first().map(String::as_str).ok_or(WeldsError::RowNowFound)?;

    let (raw_params, raw_options) = raw_expression.split_once(':').ok_or(WeldsError::RowNowFound)?;

    let (include_inactives_raw, raw_script_list) = raw_options
        .split_once(':')
        .ok_or(WeldsError::RowNowFound)?;

    let include_inactives = include_inactives_raw.trim().parse::<bool>().unwrap_or(false);

    let params: Vec<&str> = raw_params.split(';').map(str::trim).collect();

    let process_value_id = params
        .first()
        .copied()
        .filter(|value| !value.is_empty())
        .ok_or(WeldsError::RowNowFound)?
        .to_lowercase();

    let process_id = params
        .get(1)
        .copied()
        .filter(|value| !value.is_empty())
        .ok_or(WeldsError::RowNowFound)?
        .to_lowercase();

    let script_names: Vec<&str> = raw_script_list
        .split(':')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .collect();

    let (form_list_expression, field_list_expression) = load_form_query_expressions(&script_names)?;

    Ok(FormListRequest {
        process_value_id,
        process_id,
        include_inactives,
        form_list_expression,
        field_list_expression,
    })
}

fn load_form_query_expressions(
    script_names: &[&str]
) -> Result<(String, Option<String>), WeldsError> {
    let mut form_list_expression: Option<String> = None;
    let mut field_list_expression: Option<String> = None;

    for script_name in script_names {
        let Ok(query_type) = script_name.parse::<QueryType>() else {
            continue;
        };

        match query_type {
            QueryType::QueryFormListByProcessIdResultData => {
                form_list_expression = Some(
                    GetQueryExpression(script_name).ok_or_else(|| {
                        WeldsError::InsertFailed(
                            format!("SQL query expression '{}' not found", script_name)
                        )
                    })?
                );
            }
            QueryType::QueryFieldListResultData => {
                field_list_expression = Some(
                    GetQueryExpression(script_name).ok_or_else(|| {
                        WeldsError::InsertFailed(
                            format!("SQL query expression '{}' not found", script_name)
                        )
                    })?
                );
            }
            unsupported => {
                return Err(
                    WeldsError::InsertFailed(format!("Unsupported query type: {:?}", unsupported))
                );
            }
        }
    }

    let form_list_expression = form_list_expression.ok_or_else(|| {
        WeldsError::InsertFailed(
            "Missing QueryFormListByProcessIdResultData expression".to_string()
        )
    })?;

    Ok((form_list_expression, field_list_expression))
}

async fn build_process(
    process_value_id: &str,
    fallback_process_id: &str,
    processes: &[DbState<DBProcess>],
    connector: &dyn Client
) -> Result<Process, WeldsError> {
    let mut process = Process::default();
    let mut process_id = fallback_process_id.to_string();

    if process_value_id != "*" {
        let expression = GetQueryExpression(
            &QueryType::QueryProcessValueIdResultData.to_string()
        ).ok_or_else(|| {
            WeldsError::InsertFailed(
                "SQL query expression 'QueryProcessValueIdResultData' not found".to_string()
            )
        })?;

        let process_values = fetchDataAsync::<ProcessValueIdResultData>(
            &expression,
            &[&process_value_id.to_string()],
            connector
        ).await?;

        let process_value = process_values.first().ok_or(WeldsError::RowNowFound)?;

        process.process_value_id = Some(process_value.id.clone());
        process.current_step = Some(process_value.currentStep);
        process.active = Some(process_value.active);
        process.created_at = Value::from(process_value.createdAt.to_string());
        process.initial_created_at = if process_value.initialCreatedAt.is_some() {
            Some(serde_json::Value::from(process_value.initialCreatedAt.unwrap().to_string()))
        } else {
            None
        };
        process_id = process_value.processId.clone();
    } else {
        process.current_step = Some(1);
    }

    let found_process = processes
        .iter()
        .find(|candidate| candidate.id == process_id)
        .ok_or(WeldsError::RowNowFound)?;

    process.process_id = Some(found_process.id.clone());
    process.active = Some(found_process.active);
    process.process_name = found_process.process_name.clone();

    Ok(process)
}

async fn create_forms(
    field_list_expression: Option<&String>,
    form_rows: &[DbState<FormListByProcessIdResultData>],
    include_inactives: bool,
    connector: &dyn Client
) -> Result<Vec<Form>, WeldsError> {
    let mut forms = Vec::with_capacity(form_rows.len());

    for form_row in form_rows {
        forms.push(Form {
            form_id: Some(form_row.form_id.clone()),
            form_name: form_row.form_name.clone(),
            form_label: Some(form_row.form_label.clone()),
            form_position: form_row.form_position,
            active: Some(form_row.active),
            initial_created_at: if form_row.initialCreatedAt.is_some() {
                Some(serde_json::Value::from(form_row.initialCreatedAt.unwrap().to_string()))
            } else {
                None
            },
            form_fields: match field_list_expression {
                Some(field_list_expression) => {
                    let field_rows = fetchDataAsync::<FieldListResultData>(
                        field_list_expression,
                        &[&include_inactives, &form_row.form_id],
                        connector
                    ).await?;

                    let form_fields = if !field_rows.is_empty() {
                        let fields = field_rows
                            .into_iter()
                            .map(|row| map_field(row.clone()))
                            .collect();
                        Some(fields)
                    } else {
                        None
                    };
                    form_fields
                }
                None => None,
            },
            ..Default::default()
        });
    }

    Ok(forms)
}

fn map_field(field_row: FieldListResultData) -> Field {
    Field {
        field_id: Some(field_row.id),
        field_name: field_row.field_name,
        field_label: Some(field_row.field_label),
        field_type: field_row.field_type,
        field_order: Some(field_row.field_order),
        active: Some(field_row.active),
        field_mandatory: Some(field_row.field_mandatory),
        ..Default::default()
    }
}

#[allow(non_snake_case)]
pub(crate) async fn CreateFormlistByProcessId(
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    create_form_list_by_process_id(
        processes.as_slice(),
        expressions.as_slice(),
        repository.as_mut(),
        connector
    ).await
}
