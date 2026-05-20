//! This module provides functions and types for importing and managing form, process, and patient data in the database.
//!
//! # Modules
//! - `DatasetImporter`: Handles dataset import logic.
//! - `Patient`: Manages patient-related database operations.
//! - `ProcessDataset`: Handles process dataset operations.
//! - `ProcessTemplate`: Manages process template logic.
//!
//! # Structs
//! - `ValueContext`: Context for value operations, containing references to user, patient, process, and transaction data.
//! - `Creator`: Represents a creator entity with metadata such as username, names, API key, and timestamps.
//!
//! # Functions
//! - `get_query_expression`: Retrieves a query expression string for a given `QueryType`.
//! - `get_write_expression`: Retrieves a write expression string for a given `WriteToDBType`.
//! - `create_form_value_tuple`: Constructs a tuple from `FormValueIdResultData`.
//! - `fetch_form_value_id`: Extracts the form value ID from a tuple.
//! - `current_utc_naive`: Returns the current UTC time as a `NaiveDateTime`.
//! - `fetch_form_value_data`: Fetches or inserts form and process value data, updating affected rows and returning form value metadata.
//! - `insert_form_form_fields`: Inserts a form-field relationship and updates affected rows.
//! - `insert_form_form_values`: Inserts form values and their relationships, handling parent-child associations.
//! - `import_enum_options`: Imports enum options for a field, inserting new options as needed.
//! - `import_field_options`: Imports field options for a field, inserting new options as needed.
//!
//! # Dependencies
//! - Uses `chrono` for date and time handling.
//! - Uses `serde` for serialization and deserialization.
//! - Uses `welds` for database client and error handling.
//! - Relies on custom modules for database access, entities, and infrastructure.
//!
//! # Errors
//! Functions return `WeldsError` on failure, typically for missing expressions, failed inserts, or missing data.
//!
//! # Async Operations
//! Most database operations are asynchronous and require an async runtime.
pub(crate) mod DatasetImporter;
pub(crate) mod Patient;
pub(crate) mod ProcessDataset;
pub(crate) mod ProcessTemplate;

use crate::{
    DataAccess::SqlAssets::{ get_query_expression, get_write_expression },
    InternalData::Scheme::{
        EnumOptionsResultData,
        FormIdResultData,
        FormValueIdResultData,
        ProcessValueIdByPatientIdAndProcessIdResultData,
    },
    Transformation::{
        Query::Entities::FormFieldOptions::GetFormFieldOptionAsFieldOptionId,
        Write::Entities::FormFieldOption::{ InvalidateFormFieldOptions, SetFormFieldOptions },
    },
};
use chrono::NaiveDateTime;
use serde::{ Deserialize, Serialize };
use serde_json::Value;
use welds::{ state::DbState, Client, WeldsError };
use Common::Database::{ MsSqlWorker::{ executeAsync, fetchDataAsync }, current_utc_naive };
use Entities::Data::{ FieldCore::{ EnumOption, Field, FieldOption }, FormCore::Form };
use Infrastructure::Datasource::{ QueryType, WriteToDBType };

pub(crate) struct ValueContext<'a> {
    pub user_id: &'a str,
    pub patient_id: &'a str,
    pub process_value_id: &'a str,
    pub form_value_id: &'a str,
    pub child_form_value_id: Option<&'a String>,
    pub affected_rows: &'a mut u64,
    pub transaction: &'a dyn Client,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Creator {
    pub id: String,
    #[serde(rename = "username")]
    pub username: String,
    #[serde(rename = "first_name")]
    pub first_name: String,
    #[serde(rename = "last_name")]
    pub last_name: String,
    #[serde(rename = "api_key")]
    pub api_key: Option<String>,
    #[serde(rename = "created_by")]
    pub created_by: String,
    #[serde(rename = "created_at")]
    pub created_at: NaiveDateTime,
    #[serde(rename = "changed_at")]
    pub changed_at: NaiveDateTime,
}

fn create_form_value_tuple(
    data: &DbState<FormValueIdResultData>
) -> (String, (String, (NaiveDateTime, NaiveDateTime))) {
    (data.id.clone(), (data.createdBy.clone(), (data.createdAt, data.changedAt)))
}

fn overwrite_values_from_runtime(
    db_options: &mut Vec<FieldOption>,
    runtime_options: &[FieldOption]
) {
    for db_option in db_options.iter_mut() {
        if let Some(db_id) = &db_option.id {
            if
                let Some(runtime_option) = runtime_options
                    .iter()
                    .find(|runtime_option| runtime_option.id.as_ref() == Some(db_id))
            {
                db_option.value = runtime_option.value.clone();
            }
        }
    }
}

async fn apply_value_change<GetFut, SetFut, InvalidateFut, GetFn, SetFn, InvalidateFn>(
    loading: bool,
    affected_rows: &mut u64,
    getter: GetFn,
    setter: SetFn,
    invalidator: InvalidateFn,
    treat_as_empty: bool
)
    -> Result<(), WeldsError>
    where
        GetFn: FnOnce() -> GetFut,
        SetFn: FnOnce() -> SetFut,
        InvalidateFn: FnOnce() -> InvalidateFut,
        GetFut: Future<Output = Result<Option<Vec<String>>, WeldsError>>,
        SetFut: Future<Output = Result<u64, WeldsError>>,
        InvalidateFut: Future<Output = Result<u64, WeldsError>>
{
    let exists = getter().await?
        .as_ref()
        .map(|v| !v.is_empty())
        .unwrap_or(false);

    if should_set(loading, exists) {
        if !treat_as_empty {
            *affected_rows += setter().await?;
        } else {
            *affected_rows += invalidator().await?;
        }
    }

    Ok(())
}

pub(crate) fn should_set(loading: bool, exists: bool) -> bool {
    !loading || !exists
}

pub(crate) fn required_form_id(form: &Form) -> Result<&String, WeldsError> {
    form.form_id
        .as_ref()
        .ok_or_else(||
            WeldsError::InsertFailed(format!("- missing form_id for '{}'", form.form_name))
        )
}

pub(crate) fn fetch_form_value_id(
    data: &(String, (String, (NaiveDateTime, NaiveDateTime)))
) -> String {
    data.0.clone()
}

pub(crate) async fn apply_form_field_options(
    loading: bool,
    field: &Field,
    form_id: &str,
    user_id: &str,
    affected_rows: &mut u64,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    // TODO GKO: We need to decide how to handle the IDs for field options when creating templates. For now, we will set the IDs to None for templates and retain them for non-template exports. This way, we can ensure that the exported data is consistent with the original data structure while also allowing for flexibility in how templates are created and used.
    // let ids_vec;
    // let option_values = match field.field_option_values.as_ref() {
    //     Some(options) => Some(options).map(|v| &**v),
    //     None => {
    //         match field.field_options.as_ref() {
    //             Some(options) => {
    //                 ids_vec = options
    //                     .iter()
    //                     .map(|v| v.id.clone().unwrap())
    //                     .collect::<Vec<String>>();
    //                 Some(ids_vec.as_slice())
    //             }
    //             None => None,
    //         }
    //     }
    // };
    let ids_vec;
    let option_values = match field.field_options.as_ref() {
        Some(options) => {
            ids_vec = options
                .iter()
                .map(|v| v.id.clone().unwrap())
                .collect::<Vec<String>>();
            Some(ids_vec.as_slice())
        }
        None => None,
    };

    let form_id = form_id.to_string();
    let user_id = user_id.to_string();
    let field_id = field.field_id.as_ref().unwrap();
    let is_options_null = option_values.is_none() || option_values.unwrap().is_empty();

    apply_value_change(
        loading,
        affected_rows,
        || async { GetFormFieldOptionAsFieldOptionId(field_id, transaction).await },
        || async {
            SetFormFieldOptions(&form_id, field_id, &user_id, option_values, transaction).await
        },
        || async { InvalidateFormFieldOptions(&form_id, field_id, &user_id, transaction).await },
        is_options_null
    ).await?;

    Ok(*affected_rows)
}

pub(crate) async fn fetch_form_value_data(
    new: bool,
    loading: bool,
    affected_rows: &mut u64,
    form_id: &str,
    form_position: i32,
    user_id: &str,
    process_id: &str,
    patient_id: &str,
    process_value_id: &str,
    initial_created_at_by_process: Option<&Value>,
    initial_created_at_by_form: Option<&Value>,
    insert_form_values_expression: &str,
    insert_process_values_expression: &str,
    update_process_values_expression: &str,
    transaction: &dyn Client
) -> anyhow::Result<(String, (String, (NaiveDateTime, NaiveDateTime))), WeldsError> {
    let process_value_query = get_query_expression(
        QueryType::QueryProcessValueIdByPatientIdAndProcessIdResultData
    )?;

    let mut patient_id = patient_id.to_string();
    let mut process_id = process_id.to_string();
    let mut process_value_id = process_value_id.to_string();

    let process_value_results = fetchDataAsync::<ProcessValueIdByPatientIdAndProcessIdResultData>(
        &process_value_query,
        &[&patient_id, &process_id],
        transaction
    ).await?;

    let found_process_value = process_value_results
        .iter()
        .find(|row| row.id.to_lowercase().eq(&process_value_id.to_lowercase()));

    if let Some(found) = found_process_value {
        process_value_id = found.id.clone();
    }

    let user_id = &user_id.to_string();
    let form_id = &form_id.to_string();

    let is_new = new || found_process_value.is_none();

    if is_new {
        let created_at = match initial_created_at_by_process {
            Some(Value::String(timestamp_str)) => {
                let s = timestamp_str.trim_matches('\"');
                NaiveDateTime::parse_from_str(
                    s,
                    Common::Database::DATABASE_TIMESTAMP_FORMAT
                ).map_err(|err| {
                    WeldsError::InsertFailed(
                        format!("- failed to parse initial created_at for process: {}", err)
                    )
                })?
            }
            _ => current_utc_naive()?,
        };

        let result = executeAsync(
            insert_process_values_expression,
            &[&process_value_id, &patient_id, &process_id, &1, user_id, &created_at],
            transaction
        ).await?;
        *affected_rows += result.rows_affected();

        let refreshed = fetchDataAsync::<ProcessValueIdByPatientIdAndProcessIdResultData>(
            &process_value_query,
            &[&patient_id, &process_id],
            transaction
        ).await?;

        if
            let Some(found) = refreshed
                .iter()
                .find(|row| row.id.to_lowercase().eq(&process_value_id.to_lowercase()))
        {
            process_value_id = found.id.clone();
        }
    } else if let Some(found) = found_process_value {
        process_value_id = found.id.clone();
        patient_id = found.patientId.clone();
        process_id = found.processId.clone();

        let current_step = if loading { found.currentStep } else { form_position + 1 };

        let result = executeAsync(
            update_process_values_expression,
            &[&process_value_id, &patient_id, &process_id, &current_step],
            transaction
        ).await?;
        *affected_rows += result.rows_affected();

        if !loading {
            let result = executeAsync(
                insert_process_values_expression,
                &[
                    &process_value_id,
                    &patient_id,
                    &process_id,
                    &current_step,
                    user_id,
                    &found.createdAt,
                ],
                transaction
            ).await?;
            *affected_rows += result.rows_affected();
        }
    }

    let form_value_query = get_query_expression(QueryType::QueryFormValueIdResultData)?;
    let mut form_value_results = fetchDataAsync::<FormValueIdResultData>(
        &form_value_query,
        &[&patient_id, &process_value_id, form_id],
        transaction
    ).await?;

    if form_value_results.is_empty() {
        let created_at = match initial_created_at_by_form {
            Some(Value::String(timestamp_str)) => {
                let s = timestamp_str.trim_matches('\"');
                NaiveDateTime::parse_from_str(
                    s,
                    Common::Database::DATABASE_TIMESTAMP_FORMAT
                ).map_err(|err| {
                    WeldsError::InsertFailed(
                        format!("- failed to parse initial created_at for form: {}", err)
                    )
                })?
            }
            _ => current_utc_naive()?,
        };

        let result = executeAsync(
            insert_form_values_expression,
            &[&process_value_id, form_id, &patient_id, user_id, &created_at],
            transaction
        ).await?;
        *affected_rows += result.rows_affected();

        form_value_results = fetchDataAsync::<FormValueIdResultData>(
            &form_value_query,
            &[&patient_id, &process_value_id, form_id],
            transaction
        ).await?;
    }

    let form_value = form_value_results
        .first()
        .ok_or_else(|| {
            WeldsError::InsertFailed("- form value ID not found after insertion".to_string())
        })?;

    Ok(create_form_value_tuple(form_value))
}

pub(crate) async fn insert_form_form_fields(
    field_id: &str,
    form_id: &str,
    user_id: &str,
    affected_rows: &mut u64,
    insert_form_form_fields: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let transaction_result = executeAsync(
        insert_form_form_fields,
        &[&form_id.to_string(), &field_id.to_string(), &user_id.to_string()],
        transaction
    ).await?;
    *affected_rows += transaction_result.rows_affected();

    Ok(*affected_rows)
}

#[allow(unused)]
pub(crate) async fn update_form_form_fields(
    field_id: &str,
    form_id: &str,
    affected_rows: &mut u64,
    update_form_form_fields: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let transaction_result = executeAsync(
        update_form_form_fields,
        &[&form_id.to_string(), &field_id.to_string()],
        transaction
    ).await?;
    *affected_rows += transaction_result.rows_affected();

    Ok(*affected_rows)
}

pub(crate) async fn insert_form_form_values(
    patient_id: &str,
    process_value_id: &str,
    form_id: &str,
    parent_form_id: Option<&String>,
    field_id: &str,
    form_value_id: &str,
    child_form_value_id: &str,
    user_id: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affected_rows = 0;

    if let Some(parent_form_id) = parent_form_id {
        let insert_form_values_by_id_expression = get_write_expression(
            WriteToDBType::InsertFormValuesById
        )?;

        let user_id = &user_id.to_string();
        let form_id = &form_id.to_string();
        let field_id = &field_id.to_string();
        let patient_id = &patient_id.to_string();
        let form_value_id = &form_value_id.to_string();
        let process_value_id = &process_value_id.to_string();
        let child_form_value_id = &child_form_value_id.to_string();

        let result = executeAsync(
            &insert_form_values_by_id_expression,
            &[form_value_id, process_value_id, parent_form_id, patient_id, user_id],
            transaction
        ).await?;
        affected_rows += result.rows_affected();

        let query = get_query_expression(QueryType::QueryFormIdByFormValueIdResultData)?;
        let form_id_result_data = fetchDataAsync::<FormIdResultData>(
            &query,
            &[form_value_id],
            transaction
        ).await?;

        let confirmed_parent_form_id = &form_id_result_data
            .iter()
            .find(|f| f.formId.to_lowercase().eq(&parent_form_id.to_lowercase()))
            .map(|f| f.formId.clone())
            .ok_or_else(|| {
                WeldsError::InsertFailed(
                    format!(
                        "- parent form '{}' not found for form value '{}'",
                        parent_form_id,
                        form_value_id
                    )
                )
            })?;

        let insert_form_form_values_expression = get_write_expression(
            WriteToDBType::InsertFormFormValues
        )?;

        let result = executeAsync(
            &insert_form_form_values_expression,
            &[
                form_value_id,
                confirmed_parent_form_id,
                child_form_value_id,
                form_id,
                process_value_id,
                patient_id,
                field_id,
                user_id,
            ],
            transaction
        ).await?;
        affected_rows += result.rows_affected();
    }

    Ok(affected_rows)
}

pub(crate) async fn import_enum_options(
    insert_enum_option_expression: &str,
    field_id: &str,
    form_id: &str,
    user_id: &str,
    enum_options: Option<&mut Vec<EnumOption>>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affected_rows = 0;

    let Some(enum_options) = enum_options else {
        return Ok(affected_rows);
    };

    let user_id = &user_id.to_string();
    let form_id = &form_id.to_string();
    let field_id = &field_id.to_string();

    let expression = get_query_expression(QueryType::QueryEnumOptionsResultData)?;
    let option_result = fetchDataAsync::<EnumOptionsResultData>(
        &expression,
        &[&false, field_id, form_id],
        transaction
    ).await?;

    for enum_option in enum_options.iter_mut() {
        let enum_option_id = option_result
            .iter()
            .find(|row|
                row.id
                    .to_lowercase()
                    .eq(&enum_option.id.as_ref().unwrap_or(&String::new()).to_lowercase())
            )
            .map(|row| row.id.clone())
            .unwrap_or_else(|| {
                enum_option.id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
            });

        let active = *enum_option.active.get_or_insert(true);

        let position = enum_option.position
            .as_ref()
            .ok_or_else(|| {
                WeldsError::InsertFailed(
                    format!("- enum option '{}' is missing position", enum_option.option)
                )
            })?;

        let result = executeAsync(
            insert_enum_option_expression,
            &[&enum_option_id, field_id, &enum_option.option, position, &active, user_id],
            transaction
        ).await?;
        affected_rows += result.rows_affected();
    }

    Ok(affected_rows)
}

pub(crate) async fn import_field_options_and_values(
    insert_field_option_expression: &str,
    field_id: &str,
    form_id: &str,
    user_id: &str,
    field_options: Option<&mut Vec<FieldOption>>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affected_rows = 0;

    let Some(field_options) = field_options else {
        return Ok(affected_rows);
    };

    let user_id = &user_id.to_string();
    let form_id = &form_id.to_string();
    let field_id = &field_id.to_string();

    let mut fieldOptions = crate::Transformation::Query::Entities::FieldOptions::GetFieldOptions(
        &field_id,
        &form_id,
        false,
        transaction
    ).await?;

    let cloned_field_options = field_options.clone();

    *field_options = match fieldOptions.as_mut() {
        Some(options) => {
            if !options.is_empty() {
                overwrite_values_from_runtime(options, &cloned_field_options);
                options.clone()
            } else {
                cloned_field_options
            }
        }
        None => cloned_field_options,
    };

    for field_option in field_options.iter_mut() {
        let field_option_id = field_option.id.as_ref().unwrap();
        let option_value = match field_option.value.as_ref() {
            Some(v) => v,
            None => {
                // TODO GKO should be verified
                let v = Value::Null.to_string();
                let s = v.trim_matches('\"');
                &s.to_string()
            }
        };

        //if field_option.value.is_some() {
        //let option_value = field_option.value.as_ref().unwrap();
        let result = executeAsync(
            insert_field_option_expression,
            &[field_option_id, field_id, &field_option.option, option_value, user_id],
            transaction
        ).await?;
        affected_rows += result.rows_affected();
        //}
    }

    // OK read back the field options to ensure we have the correct IDs for the options, which are needed for setting the form field options in the next step. This is necessary because when importing templates, the field option IDs are not retained and are set to None, so we need to fetch the correct IDs from the database after insertion.
    let fieldOptions = crate::Transformation::Query::Entities::FieldOptions::GetFieldOptions(
        &field_id,
        &form_id,
        false,
        transaction
    ).await?;

    let cloned_field_options = field_options.clone();

    *field_options = match fieldOptions.as_ref() {
        Some(options) => {
            if !options.is_empty() { options.clone() } else { cloned_field_options }
        }
        None => cloned_field_options,
    };

    Ok(affected_rows)
}
