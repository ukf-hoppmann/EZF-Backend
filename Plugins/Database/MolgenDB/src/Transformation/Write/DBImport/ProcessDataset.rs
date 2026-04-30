//! This module provides functionality for importing and upserting process datasets into the database,
//! including forms, fields, and their values. It handles the insertion and update logic for processes,
//! forms, fields, enum options, field options, and their associated values, supporting nested forms
//! and various field types. The module ensures data consistency by checking for existing records and
//! updating or inserting as necessary, and it supports transactional operations for atomicity.
//!
//! # Main Functions
//!
//! - `import_process_dataset`: Entry point for importing a process dataset from JSON, handling the
//!   entire process, including forms and fields, and updating the affected rows count.
//! - `insert_dataset`: Orchestrates the insertion of a process and its associated forms.
//! - `insert_or_update_process`: Ensures a process exists in the database, inserting or updating as needed.
//! - `insert_forms`: Handles the insertion of forms for a process, including their fields and values.
//! - `insert_fields`: Inserts fields for a form, including enum and field options, and handles nested forms.
//! - `insert_child_forms`: Recursively inserts child forms for fields of type FORM.
//! - `insert_values`: Inserts or updates values for fields in a form, supporting all field types.
//! - `apply_value_change`: Generic helper for conditionally applying value changes based on existence and loading state.
//!
//! # Helper Functions
//!
//! - `should_set`: Determines if a value should be set based on loading and existence.
//! - `_is_empty_value`: Checks if a serde_json value is empty or null.
//! - `get_query_expression`: Retrieves the SQL query expression for a given query type.
//! - `required_form_id` / `required_process_id`: Ensures that a form or process has an ID, returning an error if missing.
//!
//! # Types
//!
//! - `Dataset`: Represents the top-level structure for importing, containing a process.
//!
//! # Error Handling
//!
//! All database operations return `Result` types, propagating errors using `WeldsError` for database-related issues
//! and `anyhow::Result` for broader error handling.
//!
//! # Usage
//!
//! This module is intended to be used as part of a larger ETL or data import pipeline, where process definitions
//! and their associated forms and fields are imported from structured JSON into a relational database.
//!
//! # Dependencies
//!
//! - Relies on the `welds` crate for database client and error types.
//! - Uses `serde` for JSON deserialization.
//! - Integrates with custom modules for data access, internal data structures, and transformation logic.
use std::future::Future;
use crate::InternalData::Scheme::{ FieldIdResultData, FormIdResultData };
use crate::Transformation::Query::Entities::BooleanValue::GetBoolValue;
use crate::Transformation::Query::Entities::DatetimeValue::{ GetDateValue, GetDatetimeValue };
use crate::Transformation::Query::Entities::EnumValue::GetEnumValueAsId;
use crate::Transformation::Query::Entities::FieldOptionValue::GetFieldOptionAsId;
use crate::Transformation::Query::Entities::NumberValue::{ GetFloatValue, GetIntValue };
use crate::Transformation::Query::Entities::TextValue::GetTextValue;
use crate::Transformation::Write::DBImport::{ ValueContext, insert_form_form_fields };
use crate::Transformation::Write::Entities::BooleanValue::InvalidateBooleanValue;
use crate::Transformation::Write::Entities::DatetimeValue::InvalidateDateTimeValue;
use crate::Transformation::Write::Entities::EnumValue::InvalidateEnumValue;
use crate::Transformation::Write::Entities::FieldOptionValue::{
    InvalidateFieldOptionValue,
    SetFieldOptionValue,
};
use crate::Transformation::Write::Entities::NumberValue::InvalidateNumberValue;
use crate::Transformation::Write::Entities::TextValue::InvalidateTextValue;
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        KindOfFieldType,
        Scheme::{ ProcessIdByProcessNameResultData, ProcessformByIdResultData },
    },
    Transformation::Write::Entities::{
        BooleanValue::SetBoolValue,
        DatetimeValue::{ SetDateValue, SetDatetimeValue },
        EnumValue::SetEnumValue,
        NumberValue::{ SetFloatValue, SetIntValue },
        TextValue::SetTextValue,
    },
};
use serde::{ Deserialize, Serialize };
use uuid::Uuid;
use welds::{ Client, WeldsError };

use Common::Database::MsSqlWorker::{ executeAsync, fetchDataAsync };
use Entities::Data::{
    FieldCore::{ EnumOption, FieldOption },
    FormCore::Form,
    ProcessCore::Process,
};
use Infrastructure::Datasource::QueryType;

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dataset {
    #[serde(rename = "process")]
    pub process: Process,
}

fn should_set(loading: bool, exists: bool) -> bool {
    !loading || !exists
}

fn _is_empty_value(v: &serde_json::Value) -> bool {
    v.is_null() ||
        v
            .as_str()
            .map(|s| s.trim().is_empty())
            .unwrap_or(false)
}

fn get_query_expression(query_type: QueryType) -> Result<String, WeldsError> {
    GetQueryExpression(&query_type.to_string()).ok_or_else(|| {
        WeldsError::InsertFailed(format!("- missing query expression for {}", query_type))
    })
}

fn required_form_id(form: &Form) -> Result<&String, WeldsError> {
    form.form_id
        .as_ref()
        .ok_or_else(||
            WeldsError::InsertFailed(format!("- missing form_id for '{}'", form.form_name))
        )
}

fn required_process_id(process: &Process) -> Result<&String, WeldsError> {
    process.process_id
        .as_ref()
        .ok_or_else(||
            WeldsError::InsertFailed(format!("- missing process_id for '{}'", process.process_name))
        )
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
    let existing_forms = fetchDataAsync::<FormIdResultData>(
        &expression,
        &[&form_name],
        transaction
    ).await?;

    let form_id = if let Some(existing) = existing_forms.first() {
        existing.formId.clone()
    } else {
        form.form_id.clone().unwrap_or_else(|| Uuid::new_v4().to_string())
    };

    form.form_id = Some(form_id.clone());

    let user_id_string = user_id.to_string();
    let result = executeAsync(
        insert_form_expression,
        &[&form_id, &form_name, &form_label, &active, &user_id_string],
        transaction
    ).await?;
    *affected_rows += result.rows_affected();

    Ok(form_id)
}

async fn insert_dataset(
    loading: bool,
    process: &mut Process,
    user_id: &str,
    affected_rows: &mut u64,
    patient_id: &mut String,
    insert_process_expression: &str,
    insert_form_expression: &str,
    insert_process_forms_expression: &str,
    insert_field_expression: &str,
    insert_enum_option_expression: &str,
    insert_field_option_expression: &str,
    insert_form_field_expression: &str,
    insert_form_form_fields_expression: &str,
    update_form_form_fields_expression: &str,
    insert_form_values_expression: &str,
    insert_process_values_expression: &str,
    update_process_values_expression: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    insert_or_update_process(
        process,
        user_id,
        affected_rows,
        insert_process_expression,
        transaction
    ).await?;

    insert_forms(
        loading,
        process,
        user_id,
        affected_rows,
        patient_id,
        insert_form_expression,
        insert_process_forms_expression,
        insert_field_expression,
        insert_enum_option_expression,
        insert_field_option_expression,
        insert_form_field_expression,
        insert_form_form_fields_expression,
        update_form_form_fields_expression,
        insert_form_values_expression,
        insert_process_values_expression,
        update_process_values_expression,
        transaction
    ).await?;

    Ok(*affected_rows)
}

async fn insert_child_forms(
    loading: bool,
    forms: &mut Vec<Form>,
    parent_form_id: Option<&String>,
    pivot_field_id: &str,
    user_id: &str,
    affected_rows: &mut u64,
    patient_id: &mut String,
    process_value_id: &str,
    form_value_id: &str,
    insert_form_expression: &str,
    insert_field_expression: &str,
    insert_enum_option_expression: &str,
    insert_field_option_expression: &str,
    insert_form_field_expression: &str,
    insert_form_form_fields_expression: &str,
    update_form_form_fields_expression: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    // for form in forms.iter_mut() {
    //     if let Some(form_id) = form.form_id.as_ref() {
    //         update_form_form_fields(
    //             pivot_field_id,
    //             form_id,
    //             affected_rows,
    //             update_form_form_fields_expression,
    //             transaction
    //         ).await?;
    //     }
    // }

    for form in forms.iter_mut() {
        upsert_form(form, user_id, affected_rows, insert_form_expression, transaction).await?;

        if let Some(form_id) = form.form_id.as_ref() {
            insert_form_form_fields(
                pivot_field_id,
                form_id,
                user_id,
                affected_rows,
                insert_form_form_fields_expression,
                transaction
            ).await?;
        }

        insert_fields(
            loading,
            form,
            user_id,
            affected_rows,
            patient_id,
            process_value_id,
            form_value_id,
            insert_form_expression,
            insert_field_expression,
            insert_enum_option_expression,
            insert_field_option_expression,
            insert_form_field_expression,
            insert_form_form_fields_expression,
            update_form_form_fields_expression,
            transaction
        ).await?;

        let form_value_id_string = form_value_id.to_string();
        let effective_form_value_id = form.parent_form_value_id
            .as_ref()
            .unwrap_or(&form_value_id_string);
        let child_form_value_id = form.child_form_value_id.as_ref();

        let mut value_ctx = ValueContext {
            user_id,
            patient_id,
            process_value_id,
            form_value_id: effective_form_value_id,
            child_form_value_id,
            affected_rows,
            transaction,
        };

        insert_values(loading, form, parent_form_id, Some(pivot_field_id), &mut value_ctx).await?;
    }

    Ok(*affected_rows)
}

async fn insert_forms(
    loading: bool,
    process: &mut Process,
    user_id: &str,
    affected_rows: &mut u64,
    patient_id: &mut String,
    insert_form_expression: &str,
    insert_process_forms_expression: &str,
    insert_field_expression: &str,
    insert_enum_option_expression: &str,
    insert_field_option_expression: &str,
    insert_form_field_expression: &str,
    insert_form_form_fields_expression: &str,
    update_form_form_fields_expression: &str,
    insert_form_values_expression: &str,
    insert_process_values_expression: &str,
    update_process_values_expression: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let new = false;
    let mut process_id = required_process_id(process)?.clone();
    let mut tmp_process_value_id = Uuid::new_v4().to_string();
    let process_value_id = process.process_value_id.as_mut().unwrap_or(&mut tmp_process_value_id);

    let forms = process.forms
        .as_mut()
        .ok_or_else(|| {
            WeldsError::InsertFailed(format!("- process '{}' has no forms", process.process_name))
        })?;

    let user_id_string = user_id.to_string();

    for form in forms.iter_mut() {
        let form_id = upsert_form(
            form,
            user_id,
            affected_rows,
            insert_form_expression,
            transaction
        ).await?;

        let form_position = form.form_position;

        let form_value_data = super::fetch_form_value_data(
            new,
            loading,
            affected_rows,
            &form_id,
            form_position,
            &user_id_string,
            &mut process_id,
            patient_id,
            process_value_id,
            insert_form_values_expression,
            insert_process_values_expression,
            update_process_values_expression,
            transaction
        ).await?;

        let form_value_id = super::fetch_form_value_id(&form_value_data);

        let process_form_expression = get_query_expression(
            QueryType::QueryProcessFormByIdResultData
        )?;
        let process_form = fetchDataAsync::<ProcessformByIdResultData>(
            &process_form_expression,
            &[&process_id, &form_id, &form_position],
            transaction
        ).await?;

        let active = *form.active.get_or_insert(true);

        if process_form.is_empty() {
            let result = executeAsync(
                insert_process_forms_expression,
                &[&process_id, &form_id, &form_position, &active, &user_id_string],
                transaction
            ).await?;
            *affected_rows += result.rows_affected();
        }

        insert_fields(
            loading,
            form,
            user_id,
            affected_rows,
            patient_id,
            process_value_id,
            &form_value_id,
            insert_form_expression,
            insert_field_expression,
            insert_enum_option_expression,
            insert_field_option_expression,
            insert_form_field_expression,
            insert_form_form_fields_expression,
            update_form_form_fields_expression,
            transaction
        ).await?;

        let parent_form_id = Some(&form_id);
        let child_form_value_id = form.child_form_value_id.as_ref();

        let mut value_ctx = ValueContext {
            user_id,
            patient_id,
            process_value_id,
            form_value_id: &form_value_id,
            child_form_value_id,
            affected_rows,
            transaction,
        };

        insert_values(loading, form, parent_form_id, None, &mut value_ctx).await?;
    }

    Ok(*affected_rows)
}

#[allow(unused)]
async fn apply_value_change_without_invalidation<GetFut, SetFut, GetFn, SetFn>(
    loading: bool,
    affected_rows: &mut u64,
    getter: GetFn,
    setter: SetFn,
    treat_as_empty: bool
)
    -> Result<(), WeldsError>
    where
        GetFn: FnOnce() -> GetFut,
        SetFn: FnOnce() -> SetFut,
        GetFut: Future<Output = Result<serde_json::Value, WeldsError>>,
        SetFut: Future<Output = Result<u64, WeldsError>>
{
    let exists = getter().await?;

    if should_set(loading, !exists.is_null()) {
        if !treat_as_empty {
            *affected_rows += setter().await?;
        }
    }

    Ok(())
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
        GetFut: Future<Output = Result<serde_json::Value, WeldsError>>,
        SetFut: Future<Output = Result<u64, WeldsError>>,
        InvalidateFut: Future<Output = Result<u64, WeldsError>>
{
    let exists = getter().await?;

    if should_set(loading, !exists.is_null()) {
        if !treat_as_empty {
            *affected_rows += setter().await?;
        } else {
            *affected_rows += invalidator().await?;
        }
    }

    Ok(())
}

pub(crate) async fn insert_or_update_process(
    process: &mut Process,
    user_id: &str,
    affected_rows: &mut u64,
    insert_process_expression: &str,
    transaction: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    let process_name = &process.process_name;
    let input_process_id = process.process_id.clone();

    let expression = get_query_expression(QueryType::QueryProcessIdByProcessNameResultData)?;

    let mut processes = fetchDataAsync::<ProcessIdByProcessNameResultData>(
        &expression,
        &[process_name],
        transaction
    ).await?;

    if let (Some(input_id), Some(existing)) = (input_process_id.as_ref(), processes.first()) {
        if existing.id != input_id.to_lowercase() {
            return Err(
                WeldsError::InsertFailed(
                    format!("- Process name '{}' already exists with a different ID", process_name)
                )
            );
        }
    }

    if processes.is_empty() {
        let process_id = process.process_id.clone().unwrap_or_else(|| Uuid::new_v4().to_string());

        process.process_id = Some(process_id.clone());

        let user_id_string = user_id.to_string();
        let result = executeAsync(
            insert_process_expression,
            &[&process_id, process_name, &user_id_string],
            transaction
        ).await?;
        *affected_rows += result.rows_affected();

        processes = fetchDataAsync::<ProcessIdByProcessNameResultData>(
            &expression,
            &[process_name],
            transaction
        ).await?;
    }

    let persisted = processes
        .first()
        .ok_or_else(|| {
            WeldsError::InsertFailed(
                format!("- Process '{}' not found after insertion", process_name)
            )
        })?;

    process.process_id = Some(persisted.id.clone());
    Ok(())
}

pub(crate) async fn insert_fields(
    loading: bool,
    form: &mut Form,
    user_id: &str,
    affected_rows: &mut u64,
    patient_id: &mut String,
    process_value_id: &str,
    form_value_id: &str,
    insert_form_expression: &str,
    insert_field_expression: &str,
    insert_enum_option_expression: &str,
    insert_field_option_expression: &str,
    insert_form_field_expression: &str,
    insert_form_form_fields_expression: &str,
    update_form_form_fields_expression: &str,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let form_id = required_form_id(form)?.clone();

    let form_fields = form.form_fields
        .as_mut()
        .ok_or_else(|| {
            WeldsError::InsertFailed(format!("- form '{}' has no form_fields", form.form_name))
        })?;

    let user_id_string = user_id.to_string();

    for (field_position, field) in form_fields.iter_mut().enumerate() {
        let field_name = field.field_name.clone();
        let field_label = field.field_label.clone().unwrap_or_else(|| field_name.clone());
        let field_type = field.field_type.clone();
        let field_abbreviation = field.field_abbreviation
            .clone()
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let field_mandatory = field.field_mandatory.unwrap_or(false);
        let active = *field.active.get_or_insert(true);

        let mut enum_options: Option<Vec<EnumOption>> = field.enum_options.clone();
        let mut field_options: Option<Vec<FieldOption>> = field.field_options.clone();

        let expression = get_query_expression(QueryType::QueryFieldIdByFieldNameResultData)?;
        let existing_fields = fetchDataAsync::<FieldIdResultData>(
            &expression,
            &[&field_name, &field_type],
            transaction
        ).await?;

        let field_id = if let Some(existing) = existing_fields.first() {
            existing.fieldId.clone()
        } else {
            field.field_id.clone().unwrap_or_else(|| Uuid::new_v4().to_string())
        };

        field.field_id = Some(field_id.clone());

        let result = executeAsync(
            insert_field_expression,
            &[
                &field_id,
                &field_name,
                &field_label,
                &field_abbreviation,
                &field_type,
                &active,
                &user_id_string,
            ],
            transaction
        ).await?;
        *affected_rows += result.rows_affected();

        if let Ok(field_kind) = field_type.to_uppercase().parse::<KindOfFieldType>() {
            match field_kind {
                KindOfFieldType::ENUM => {
                    *affected_rows += super::import_enum_options(
                        insert_enum_option_expression,
                        &field_id,
                        &form_id,
                        &user_id_string,
                        enum_options.as_mut(),
                        transaction
                    ).await?;
                }
                KindOfFieldType::FORM => {
                    *affected_rows += super::import_field_options(
                        insert_field_option_expression,
                        &field_id,
                        &form_id,
                        &user_id_string,
                        field_options.as_mut(),
                        transaction
                    ).await?;

                    if let Some(forms) = field.field_child_forms.as_mut() {
                        let parent_form_id = Some(&form_id);

                        Box::pin(
                            insert_child_forms(
                                loading,
                                forms,
                                parent_form_id,
                                &field_id,
                                user_id,
                                affected_rows,
                                patient_id,
                                process_value_id,
                                form_value_id,
                                insert_form_expression,
                                insert_field_expression,
                                insert_enum_option_expression,
                                insert_field_option_expression,
                                insert_form_field_expression,
                                insert_form_form_fields_expression,
                                update_form_form_fields_expression,
                                transaction
                            )
                        ).await?;
                    }
                }
                _ => {}
            }
        }

        let field_position = field_position as i32;
        let result = executeAsync(
            insert_form_field_expression,
            &[&form_id, &field_id, &field_mandatory, &field_position, &active, &user_id_string],
            transaction
        ).await?;
        *affected_rows += result.rows_affected();
    }

    Ok(*affected_rows)
}

pub(crate) async fn insert_values(
    loading: bool,
    form: &Form,
    parent_form_id: Option<&String>,
    pivot_field_id: Option<&str>,
    ctx: &mut ValueContext<'_>
) -> Result<(), WeldsError> {
    let form_id = form.form_id
        .as_ref()
        .ok_or_else(|| {
            WeldsError::InsertFailed(format!("Form ID missing for '{}'", form.form_name))
        })?;

    let user_id_string = ctx.user_id.to_string();
    let process_value_id_string = ctx.process_value_id.to_string();

    if let Some(child_id) = ctx.child_form_value_id {
        let field_id = pivot_field_id.ok_or_else(||
            WeldsError::InsertFailed("Missing pivot field ID".to_string())
        )?;
        let field_id_string = field_id.to_string();

        *ctx.affected_rows += crate::Transformation::Write::DBImport::insert_form_form_values(
            ctx.patient_id,
            &process_value_id_string,
            form_id,
            parent_form_id,
            &field_id_string,
            ctx.form_value_id,
            child_id,
            &user_id_string,
            ctx.transaction
        ).await?;
    }

    let form_fields = match form.form_fields.as_ref() {
        Some(fields) => fields,
        None => {
            return Ok(());
        }
    };

    let form_value_id_string = ctx.form_value_id.to_string();
    let active_form_value_id = ctx.child_form_value_id.unwrap_or(&form_value_id_string);

    for field in form_fields {
        let field_id = match field.field_id.as_ref() {
            Some(id) => id,
            None => {
                continue;
            }
        };

        let field_type = match field.field_type.to_uppercase().parse::<KindOfFieldType>() {
            Ok(kind) => kind,
            Err(_) => {
                continue;
            }
        };

        let value = &field.field_value;
        let is_null = value.is_null();
        let is_empty = value
            .as_str()
            .map(|s| s.trim().is_empty())
            .unwrap_or(false);

        match field_type {
            KindOfFieldType::ENUM => {
                apply_value_change(
                    loading,
                    ctx.affected_rows,
                    || async {
                        GetEnumValueAsId(
                            field_id,
                            ctx.patient_id,
                            &process_value_id_string,
                            form_id,
                            &mut Some(active_form_value_id.clone()),
                            ctx.transaction
                        ).await
                    },
                    || async {
                        SetEnumValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            value,
                            ctx.transaction
                        ).await
                    },
                    || async {
                        InvalidateEnumValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            ctx.transaction
                        ).await
                    },
                    is_null
                ).await?;
            }

            KindOfFieldType::STR => {
                apply_value_change(
                    loading,
                    ctx.affected_rows,
                    || async {
                        GetTextValue(
                            field_id,
                            ctx.patient_id,
                            &process_value_id_string,
                            form_id,
                            &mut Some(active_form_value_id.clone()),
                            ctx.transaction
                        ).await
                    },
                    || async {
                        SetTextValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            value,
                            ctx.transaction
                        ).await
                    },
                    || async {
                        InvalidateTextValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            ctx.transaction
                        ).await
                    },
                    is_null || is_empty
                ).await?;
            }

            KindOfFieldType::DATE => {
                apply_value_change(
                    loading,
                    ctx.affected_rows,
                    || async {
                        GetDateValue(
                            field_id,
                            ctx.patient_id,
                            &process_value_id_string,
                            form_id,
                            &mut Some(active_form_value_id.clone()),
                            ctx.transaction
                        ).await
                    },
                    || async {
                        SetDateValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            value,
                            ctx.transaction
                        ).await
                    },
                    || async {
                        InvalidateDateTimeValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            ctx.transaction
                        ).await
                    },
                    is_null
                ).await?;
            }

            KindOfFieldType::DATETIME => {
                apply_value_change(
                    loading,
                    ctx.affected_rows,
                    || async {
                        GetDatetimeValue(
                            field_id,
                            ctx.patient_id,
                            &process_value_id_string,
                            form_id,
                            &mut Some(active_form_value_id.clone()),
                            ctx.transaction
                        ).await
                    },
                    || async {
                        SetDatetimeValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            value,
                            ctx.transaction
                        ).await
                    },
                    || async {
                        InvalidateDateTimeValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            ctx.transaction
                        ).await
                    },
                    is_null
                ).await?;
            }

            KindOfFieldType::BOOL => {
                apply_value_change(
                    loading,
                    ctx.affected_rows,
                    || async {
                        GetBoolValue(
                            field_id,
                            ctx.patient_id,
                            &process_value_id_string,
                            form_id,
                            &mut Some(active_form_value_id.clone()),
                            ctx.transaction
                        ).await
                    },
                    || async {
                        SetBoolValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            value,
                            ctx.transaction
                        ).await
                    },
                    || async {
                        InvalidateBooleanValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            ctx.transaction
                        ).await
                    },
                    is_null
                ).await?;
            }

            KindOfFieldType::INTEGER => {
                apply_value_change(
                    loading,
                    ctx.affected_rows,
                    || async {
                        GetIntValue(
                            field_id,
                            ctx.patient_id,
                            &process_value_id_string,
                            form_id,
                            &mut Some(active_form_value_id.clone()),
                            ctx.transaction
                        ).await
                    },
                    || async {
                        SetIntValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            value,
                            ctx.transaction
                        ).await
                    },
                    || async {
                        InvalidateNumberValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            ctx.transaction
                        ).await
                    },
                    is_null
                ).await?;
            }

            KindOfFieldType::FLOAT => {
                apply_value_change(
                    loading,
                    ctx.affected_rows,
                    || async {
                        GetFloatValue(
                            field_id,
                            ctx.patient_id,
                            &process_value_id_string,
                            form_id,
                            &mut Some(active_form_value_id.clone()),
                            ctx.transaction
                        ).await
                    },
                    || async {
                        SetFloatValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            value,
                            ctx.transaction
                        ).await
                    },
                    || async {
                        InvalidateNumberValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            ctx.transaction
                        ).await
                    },
                    is_null
                ).await?;
            }

            KindOfFieldType::FORM => {
                apply_value_change(
                    loading,
                    ctx.affected_rows,
                    || async { GetFieldOptionAsId(field_id, ctx.transaction).await },
                    || async {
                        SetFieldOptionValue(
                            form_id,
                            field_id,
                            &user_id_string,
                            value,
                            ctx.transaction
                        ).await
                    },
                    || async {
                        InvalidateFieldOptionValue(
                            active_form_value_id,
                            field_id,
                            &user_id_string,
                            ctx.transaction
                        ).await
                    },
                    is_null
                ).await?;
            }

            KindOfFieldType::Unknown => {
                // optional: loggen statt ignorieren
            }
        }
    }

    Ok(())
}

pub(crate) async fn import_process_dataset(
    json: &str,
    loading: bool,
    patient_id: &mut String,
    user_id: &str,
    insert_process_expression: &str,
    insert_form_expression: &str,
    insert_process_forms_expression: &str,
    insert_field_expression: &str,
    insert_enum_option_expression: &str,
    insert_field_option_expression: &str,
    insert_form_field_expression: &str,
    insert_form_form_fields_expression: &str,
    update_form_form_fields_expression: &str,
    insert_form_values_expression: &str,
    insert_process_values_expression: &str,
    update_process_values_expression: &str,
    affected_rows: &mut u64,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let result = match serde_json::from_str::<Dataset>(json).as_mut() {
        Ok(dataset) => {
            insert_dataset(
                loading,
                &mut dataset.process,
                user_id,
                affected_rows,
                patient_id,
                insert_process_expression,
                insert_form_expression,
                insert_process_forms_expression,
                insert_field_expression,
                insert_enum_option_expression,
                insert_field_option_expression,
                insert_form_field_expression,
                insert_form_form_fields_expression,
                update_form_form_fields_expression,
                insert_form_values_expression,
                insert_process_values_expression,
                update_process_values_expression,
                transaction
            ).await?;
            *affected_rows
        }
        Err(_) => 0,
    };

    Ok(result)
}
