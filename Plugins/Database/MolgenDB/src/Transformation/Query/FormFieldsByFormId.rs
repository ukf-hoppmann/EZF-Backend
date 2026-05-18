//! Builds and appends a fully-populated [`Form`] (including its fields, options, values, and
//! optional child forms) for a specific `form_id` into `repository.molgenDbData`.
//!
//! # Overview
//! This query transformation:
//! - Parses the first expression into request parameters (recursion pattern, process/form IDs,
//!   active filtering, and SQL query scripts).
//! - Resolves process context (`patient_id`, `process_id`, optional `form_value_id`).
//! - Loads the target form (first by process context, then by direct form lookup fallback).
//! - Loads all fields for the form.
//! - For each field:
//!   - Creates base metadata (`id`, label, type, order, active).
//!   - Loads field options for specific types (`ENUM`, `FORM`).
//!   - Loads persisted field value when a concrete process value is provided.
//!   - Resolves and validates child forms for nested `FORM` fields.
//! - Pushes the resulting [`Form`] into the repository.
//!
//! # Expression contract
//! Expects `expressions.first()` in the shape:
//! `recursion_pattern;process_value_id;process_id;form_id:<include_inactives>:<query_scripts...>`
//!
//! Query scripts must include resolvable entries for:
//! - `QueryFormListByProcessIdResultData`
//! - `QueryFieldListResultData`
//!
//! # Special behavior
//! - `process_value_id == "*"` enables wildcard mode:
//!   - Skips persisted field-value loading.
//!   - Uses fallback process context and may still resolve child forms for `FORM` options.
//! - For nested form values, child-form consistency is validated and returns an error when parent
//!   linkage appears invalid.
//!
//! # Errors
//! Returns [`WeldsError`] when:
//! - Required expression parts are missing/malformed.
//! - Required query expressions cannot be resolved.
//! - Database fetches fail or expected rows are absent.
//! - Field type parsing fails.
//! - Child form validation detects inconsistent parent/child linkage.
//!
//! # Public entrypoint
//! [`CreateFormFieldsByFormId`] is a compatibility wrapper around
//! [`create_form_fields_by_form_id`].
use crate::DataAccess::get_query_expression;
use crate::InternalData::Scheme::{
    FormIdResultData,
    FormListByFormIdResultData,
    FormValueIdResultData,
    ProcessformByIdResultData,
};
use crate::Transformation::Query::{ ChildFormPivotId, row_not_found };
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        KindOfFieldType,
        process::DBProcess,
        Scheme::{ FieldListResultData, FormListByProcessIdResultData, ProcessValueIdResultData },
    },
};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{ FieldCore::Field, FormCore::Form },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;
use serde_json::Value;
use welds::{ Client, WeldsError, state::DbState };

struct FormFieldRequest {
    recursion_pattern: String,
    process_value_id: String,
    process_id: String,
    form_id: String,
    include_inactives: bool,
    form_list_query: String,
    field_list_query: String,
}

struct ProcessContext {
    patient_id: String,
    process_id: String,
    form_value_id: Option<String>,
}

impl ProcessContext {
    fn has_process_value(&self, process_value_id: &str) -> bool {
        self.patient_id != "*" && process_value_id != "*"
    }
}

pub(crate) async fn create_form_fields_by_form_id(
    export: bool,
    username: &str,
    processes: &[DbState<DBProcess>],
    expressions: &[String],
    repository: &mut CoreDataRepository,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    let request = parse_form_field_request(expressions)?;

    let mut context = load_process_context(
        &request.process_value_id,
        &request.process_id,
        &request.form_id,
        connector
    ).await?;

    let found_form = load_form(
        &request.form_list_query,
        request.include_inactives,
        &context.process_id,
        &request.form_id,
        connector
    ).await?;

    let field_results = load_fields(
        &request.field_list_query,
        request.include_inactives,
        &request.form_id,
        connector
    ).await?;

    let mut fields = Vec::with_capacity(field_results.len());

    for field_result in &field_results {
        let field = build_field(
            username,
            processes,
            field_result,
            &request,
            &mut context,
            connector
        ).await?;

        fields.push(field);
    }

    let form_value_id = if !export && request.process_value_id != "*" {
        let process_form_expression = get_query_expression(
            QueryType::QueryProcessFormByIdResultData
        )?;
        let process_form = fetchDataAsync::<ProcessformByIdResultData>(
            &process_form_expression,
            &[&context.process_id, &found_form.form_id, &found_form.form_position],
            connector
        ).await?;

        let form_value_id = if !process_form.is_empty() {
            context.form_value_id.clone()
        } else {
            None
        };
        form_value_id
    } else {
        None
    };

    let form = Box::new(Form {
        form_id: Some(found_form.form_id),
        form_name: found_form.form_name,
        form_label: Some(found_form.form_label),
        form_position: found_form.form_position,
        active: Some(found_form.active),
        form_fields: Some(fields),
        child_form_value_id: form_value_id.clone(), // used for the UI, because the form value id is needed to link child forms to their parent form value and the child_form_value_id is needed for it's own.
        initial_created_at: if form_value_id.as_ref().is_some() {
            let value_id = form_value_id.as_ref().unwrap();
            super::get_initial_created_timestamp(
                &get_query_expression(QueryType::QueryInitialCreatedAtByFormValueIdResultData)?,
                value_id,
                connector
            ).await?
        } else {
            None
        },
        ..Default::default()
    });

    repository.molgenDbData.push(form);

    Ok(())
}

fn parse_form_field_request(expressions: &[String]) -> Result<FormFieldRequest, WeldsError> {
    let first_expression = expressions.first().ok_or_else(row_not_found)?;

    let (left_part, right_part) = first_expression.split_once(':').ok_or_else(row_not_found)?;

    let (include_inactives_part, scripts_part) = right_part
        .split_once(':')
        .ok_or_else(row_not_found)?;

    let include_inactives = include_inactives_part.contains("true");
    let (form_list_query, field_list_query) = resolve_queries(scripts_part)?;

    let params: Vec<_> = left_part.split(';').map(str::trim).collect();

    let [recursion_pattern, process_value_id, process_id, form_id]: [&str; 4] = params
        .try_into()
        .map_err(|_| WeldsError::RowNowFound)?;

    Ok(FormFieldRequest {
        recursion_pattern: recursion_pattern.to_lowercase(),
        process_value_id: process_value_id.to_lowercase(),
        process_id: process_id.to_lowercase(),
        form_id: form_id.to_lowercase(),
        include_inactives,
        form_list_query,
        field_list_query,
    })
}

fn resolve_queries(scripts_part: &str) -> Result<(String, String), WeldsError> {
    let mut form_list_query = None;
    let mut field_list_query = None;

    for script in scripts_part.split(':') {
        let Ok(query_type) = script.parse::<QueryType>() else {
            continue;
        };

        match query_type {
            QueryType::QueryFormListByProcessIdResultData => {
                form_list_query = Some(GetQueryExpression(script).ok_or_else(row_not_found)?);
            }

            QueryType::QueryFieldListResultData => {
                field_list_query = Some(GetQueryExpression(script).ok_or_else(row_not_found)?);
            }

            _ => {}
        }
    }

    Ok((form_list_query.ok_or_else(row_not_found)?, field_list_query.ok_or_else(row_not_found)?))
}

async fn load_process_context(
    process_value_id: &str,
    fallback_process_id: &str,
    form_id: &str,
    connector: &dyn Client
) -> Result<ProcessContext, WeldsError> {
    if process_value_id == "*" {
        return Ok(ProcessContext {
            patient_id: "*".to_string(),
            process_id: fallback_process_id.to_string(),
            form_value_id: None,
        });
    }

    let process_value_expression = GetQueryExpression(
        &QueryType::QueryProcessValueIdResultData.to_string()
    ).ok_or_else(row_not_found)?;

    let process_values = fetchDataAsync::<ProcessValueIdResultData>(
        &process_value_expression,
        &[&process_value_id.to_string()],
        connector
    ).await?;

    let process_value = process_values.first().ok_or_else(row_not_found)?;

    let patient_id = process_value.patientId.clone();
    let process_id = process_value.processId.clone();

    let form_value_expression = GetQueryExpression(
        &QueryType::QueryFormValueIdResultData.to_string()
    ).ok_or_else(row_not_found)?;

    let form_value_results = fetchDataAsync::<FormValueIdResultData>(
        &form_value_expression,
        &[&patient_id, &process_value_id.to_string(), &form_id.to_string()],
        connector
    ).await?;

    // TODO GKO: Here we need to push initial created at timestamp

    Ok(ProcessContext {
        patient_id,
        process_id,
        form_value_id: form_value_results.first().map(|r| r.id.clone()),
    })
}

async fn load_form(
    form_list_query: &str,
    include_inactives: bool,
    process_id: &str,
    form_id: &str,
    connector: &dyn Client
) -> Result<FormListByProcessIdResultData, WeldsError> {
    let form_list_result = fetchDataAsync::<FormListByProcessIdResultData>(
        form_list_query,
        &[&include_inactives, &process_id.to_string()],
        connector
    ).await?;

    if let Some(form) = form_list_result.iter().find(|form| form.form_id == form_id) {
        return Ok(FormListByProcessIdResultData {
            id: form.id.clone(),
            form_id: form.form_id.clone(),
            form_name: form.form_name.clone(),
            form_label: form.form_label.clone(),
            form_position: form.form_position,
            active: form.active,
        });
    }

    load_form_by_form_id(include_inactives, form_id, connector).await
}

async fn load_form_by_form_id(
    include_inactives: bool,
    form_id: &str,
    connector: &dyn Client
) -> Result<FormListByProcessIdResultData, WeldsError> {
    let expression = GetQueryExpression(
        &QueryType::QueryFormListByFormIdResultData.to_string()
    ).ok_or_else(row_not_found)?;

    let results = fetchDataAsync::<FormListByFormIdResultData>(
        &expression,
        &[&include_inactives, &form_id.to_string()],
        connector
    ).await?;

    let form = results.first().ok_or_else(row_not_found)?;

    Ok(FormListByProcessIdResultData {
        id: form.id.clone(),
        form_id: form.id.clone(),
        form_name: form.form_name.clone(),
        form_label: form.form_label.clone(),
        form_position: 0,
        active: form.active,
    })
}

async fn load_fields(
    field_list_query: &str,
    include_inactives: bool,
    form_id: &str,
    connector: &dyn Client
) -> Result<Vec<DbState<FieldListResultData>>, WeldsError> {
    fetchDataAsync::<FieldListResultData>(
        field_list_query,
        &[&include_inactives, &form_id.to_string()],
        connector
    ).await
}

async fn build_field(
    username: &str,
    processes: &[DbState<DBProcess>],
    field_result: &FieldListResultData,
    request: &FormFieldRequest,
    context: &mut ProcessContext,
    connector: &dyn Client
) -> Result<Field, WeldsError> {
    let (mut field, field_type) = build_base_field(field_result)?;
    let field_id = field_result.id.as_str();

    populate_field_options(&mut field, field_id, field_type, request, connector).await?;

    field.field_options = super::Entities::FieldOptions::GetFieldOptions(
        &field_id.to_string(),
        &request.form_id,
        request.include_inactives,
        connector
    ).await?;

    // TODO GKO: We need to decide how to handle the IDs for enum options and field options when creating templates. For now, we will set the IDs to None for templates and retain them for non-template exports. This way, we can ensure that the exported data is consistent with the original data structure while also allowing for flexibility in how templates are created and used.
    // field.field_option_values =
    //     super::Entities::FormFieldOptions::GetFormFieldOptionAsFieldOptionId(
    //         &field_id.to_string(),
    //         connector
    //     ).await?;

    if context.has_process_value(&request.process_value_id) {
        field.field_value = load_field_value(
            username,
            processes,
            &mut field,
            field_id,
            field_type,
            request,
            context,
            connector
        ).await?;
    }

    Ok(field)
}

fn build_base_field(
    field_result: &FieldListResultData
) -> Result<(Field, KindOfFieldType), WeldsError> {
    let field_type = field_result.field_type
        .to_uppercase()
        .parse::<KindOfFieldType>()
        .map_err(|_| WeldsError::RowNowFound)?;

    let field = Field {
        field_id: Some(field_result.id.clone()),
        field_name: field_result.field_name.clone(),
        field_label: Some(field_result.field_label.clone()),
        field_type: field_result.field_type.clone(),
        field_order: Some(field_result.field_order),
        active: Some(field_result.active),
        ..Default::default()
    };

    Ok((field, field_type))
}

async fn populate_field_options(
    field: &mut Field,
    field_id: &str,
    field_type: KindOfFieldType,
    request: &FormFieldRequest,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    match field_type {
        KindOfFieldType::ENUM => {
            field.enum_options = super::Entities::EnumOptions::GetEnumOptions(
                &field_id.to_string(),
                &request.form_id,
                request.include_inactives,
                connector
            ).await?;
        }

        KindOfFieldType::FORM => {
            let pivot_id = ChildFormPivotId::FieldId(&field_id);
            let pivot_id_string = pivot_id.as_str().to_string();
            let expression = GetQueryExpression(
                &QueryType::QueryFormIdByParentFieldIdResultData.to_string()
            ).unwrap();
            let child_form_Ids = fetchDataAsync::<FormIdResultData>(
                &expression,
                &[&pivot_id_string],
                connector
            ).await?;

            for formIdResult in child_form_Ids {
                field.field_child_form_id = Some(formIdResult.formId.clone());
            }
        }

        _ => {}
    }

    Ok(())
}

async fn load_field_value(
    username: &str,
    processes: &[DbState<DBProcess>],
    field: &mut Field,
    field_id: &str,
    field_type: KindOfFieldType,
    request: &FormFieldRequest,
    context: &mut ProcessContext,
    connector: &dyn Client
) -> Result<Value, WeldsError> {
    let fieldId = field_id.to_string();

    match field_type {
        KindOfFieldType::ENUM => {
            super::Entities::EnumValue::GetEnumValueAsId(
                &fieldId,
                &context.patient_id,
                &request.process_value_id,
                &request.form_id,
                &mut context.form_value_id,
                connector
            ).await
        }

        KindOfFieldType::STR => {
            super::Entities::TextValue::GetTextValue(
                &fieldId,
                &context.patient_id,
                &request.process_value_id,
                &request.form_id,
                &mut context.form_value_id,
                connector
            ).await
        }

        KindOfFieldType::BOOL => {
            super::Entities::BooleanValue::GetBoolValue(
                &fieldId,
                &context.patient_id,
                &request.process_value_id,
                &request.form_id,
                &mut context.form_value_id,
                connector
            ).await
        }

        KindOfFieldType::INTEGER => {
            super::Entities::NumberValue::GetIntValue(
                &fieldId,
                &context.patient_id,
                &request.process_value_id,
                &request.form_id,
                &mut context.form_value_id,
                connector
            ).await
        }

        KindOfFieldType::FLOAT => {
            super::Entities::NumberValue::GetFloatValue(
                &fieldId,
                &context.patient_id,
                &request.process_value_id,
                &request.form_id,
                &mut context.form_value_id,
                connector
            ).await
        }

        KindOfFieldType::DATE => {
            super::Entities::DatetimeValue::GetDateValue(
                &fieldId,
                &context.patient_id,
                &request.process_value_id,
                &request.form_id,
                &mut context.form_value_id,
                connector
            ).await
        }

        KindOfFieldType::DATETIME => {
            super::Entities::DatetimeValue::GetDatetimeValue(
                &fieldId,
                &context.patient_id,
                &request.process_value_id,
                &request.form_id,
                &mut context.form_value_id,
                connector
            ).await
        }

        KindOfFieldType::FORM => {
            load_form_field_value(username, processes, field, request, context, connector).await
        }

        _ => Err(WeldsError::RowNowFound),
    }
}

async fn load_form_field_value(
    username: &str,
    processes: &[DbState<DBProcess>],
    field: &mut Field,
    request: &FormFieldRequest,
    context: &mut ProcessContext,
    connector: &dyn Client
) -> Result<Value, WeldsError> {
    let Some(current_form_value_id) = context.form_value_id.as_ref() else {
        return Ok(Value::Null);
    };

    let pivot_id = ChildFormPivotId::FormId(&request.form_id);
    let pivot_id_string = pivot_id.as_str().to_string();
    field.field_child_forms = super::get_child_forms_recursively(
        username,
        &pivot_id_string,
        Some(current_form_value_id),
        Some(&context.patient_id),
        Some(&request.process_value_id),
        processes,
        request.include_inactives,
        &request.recursion_pattern,
        connector
    ).await?;

    validate_child_forms(&request.form_id, field, current_form_value_id)?;

    Ok(field.field_value.clone())
}

fn validate_child_forms(
    form_id: &str,
    field: &Field,
    current_form_value_id: &str
) -> Result<(), WeldsError> {
    let Some(child_forms) = field.field_child_forms.as_ref() else {
        return Ok(());
    };

    if super::has_errors(None, child_forms, current_form_value_id) {
        return Err(
            WeldsError::Database(
                welds::connections::Error
                    ::ColumnNotFound(
                        format!(
                            "Possible form id {:?} matches not for parent form id #{:?}",
                            form_id,
                            current_form_value_id
                        )
                    )
                    .into()
            )
        );
    }

    Ok(())
}

#[allow(non_snake_case)]
pub(crate) async fn CreateFormFieldsByFormId(
    username: &str,
    processes: &[DbState<DBProcess>],
    expressions: &[String],
    repository: &mut CoreDataRepository,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    let export = false;
    create_form_fields_by_form_id(
        export,
        username,
        processes,
        expressions,
        repository,
        connector
    ).await
}
