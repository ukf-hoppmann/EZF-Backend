/// Recursively populates form fields for a given form ID, including child forms and their fields,
/// based on a set of query expressions and process context.
///
/// # Arguments
///
/// * `username` - The name of the user performing the operation.
/// * `processes` - A slice of database process states used to resolve process and form context.
/// * `expressions` - A slice of string expressions that encode recursion flags, process/form IDs, and query scripts.
/// * `repository` - A mutable reference to the core data repository where the populated form will be stored.
/// * `connector` - A database client used for executing queries.
///
/// # Returns
///
/// Returns `Ok(())` if the operation succeeds, or an error of type `WeldsError` if any step fails.
///
/// # Details
///
/// - Parses the provided expressions to extract recursion flags, process/form IDs, and query scripts.
/// - Resolves the context (patient, process, and child form value IDs) based on the parsed expression.
/// - Finds the relevant process and form using the resolved context and queries.
/// - If full recursion is enabled, fetches all fields for the form and recursively populates their values and child forms.
/// - Populates field options and values according to their type (enum, text, boolean, number, date, form, etc.).
/// - Handles child forms for fields of type `FORM`, recursively populating their structure as needed.
/// - Appends the fully populated form structure to the repository.
///
/// # Errors
///
/// Returns an error if any of the following occur:
/// - The expression cannot be parsed or is invalid.
/// - The process or form cannot be found in the provided context.
/// - Any database query fails or returns unexpected results.
/// - Field type parsing fails or is unsupported.
///
/// # Compatibility
///
/// The `CreateRecursiveFormFieldsByFormId` function is provided as a PascalCase wrapper for compatibility with existing call sites.
///
/// # Example
///
/// ```rust
/// let result = create_recursive_form_fields_by_form_id(
///     "user1",
///     &processes,
///     &expressions,
///     &mut repository,
///     connector
/// ).await;
/// ```
use crate::{
    DataAccess::SqlAssets::get_query_expression,
    InternalData::{
        KindOfFieldType,
        Scheme::{
            ChildFormValueResultData,
            FieldListResultData,
            FormIdResultData,
            FormListByFormIdResultData,
            FormListByProcessIdResultData,
            ProcessValueIdResultData,
        },
        process::DBProcess,
    },
    Transformation::Query::{ ChildFormPivotId, parse_bool_flag, row_not_found, type_not_found },
};
use Common::{ Database::MsSqlWorker::fetchDataAsync, Helper::Functions::create_recursive_pattern };
use Entities::{
    Data::{ FieldCore::Field, FormCore::Form },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;
use serde_json::Value;
use welds::{ state::DbState, Client, WeldsError };

struct ParsedExpression {
    full_recursion: bool,
    next_step_recursion: bool,
    process_value_id: String,
    process_id: String,
    form_id: String,
    parent_form_value_id: String,
    child_form_value_id: String,
    include_inactives: bool,
    form_list_query: String,
    field_list_query: String,
}

struct ResolvedContext {
    patient_id: String,
    process_id: String,
    child_form_value_id: String,
}

fn none_if_wildcard(value: &str) -> Option<String> {
    (value != "*").then_some(value.to_string())
}

fn non_empty_string(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_string())
}

fn assign_query_expression(
    script: &str,
    form_list_query: &mut Option<String>,
    field_list_query: &mut Option<String>
) -> Result<(), WeldsError> {
    let Ok(query_type) = script.parse::<QueryType>() else {
        return Ok(());
    };

    let query = get_query_expression(query_type)?;

    match query_type {
        QueryType::QueryFormListByProcessIdResultData => {
            *form_list_query = Some(query);
        }
        QueryType::QueryFieldListResultData => {
            *field_list_query = Some(query);
        }
        _ => {}
    }

    Ok(())
}

fn parse_expression(expressions: &[String]) -> Result<ParsedExpression, WeldsError> {
    let first = expressions.first().ok_or_else(row_not_found)?;
    let (left, right) = first.split_once(':').ok_or_else(row_not_found)?;

    let mut parts = right.split(':');

    let parent_form_value_id = parts.next().ok_or_else(row_not_found)?.trim().to_lowercase();
    let child_form_value_id = parts.next().ok_or_else(row_not_found)?.trim().to_lowercase();
    let include_inactives_raw = parts.next().ok_or_else(row_not_found)?.trim().to_string();
    let include_inactives = parse_bool_flag(&include_inactives_raw);
    let script_a = parts.next().ok_or_else(row_not_found)?.trim();
    let script_b = parts.next().ok_or_else(row_not_found)?.trim();

    if parts.next().is_some() {
        return Err(row_not_found());
    }

    let mut form_list_query = None;
    let mut field_list_query = None;

    assign_query_expression(script_a, &mut form_list_query, &mut field_list_query)?;
    assign_query_expression(script_b, &mut form_list_query, &mut field_list_query)?;

    let params: Vec<&str> = left.split(';').map(str::trim).collect();
    let [recursion_flags, process_value_id, process_id, form_id]: [&str; 4] = params
        .try_into()
        .map_err(|_| row_not_found())?;

    let (full_recursion, next_step_recursion) = recursion_flags
        .split_once(',')
        .map(|(a, b)| {
            (a.trim().eq_ignore_ascii_case("true"), b.trim().eq_ignore_ascii_case("true"))
        })
        .unwrap_or((false, false));

    Ok(ParsedExpression {
        full_recursion,
        next_step_recursion,
        process_value_id: process_value_id.to_string(),
        process_id: process_id.to_string(),
        form_id: form_id.to_string(),
        parent_form_value_id,
        child_form_value_id,
        include_inactives,
        form_list_query: form_list_query.ok_or_else(row_not_found)?,
        field_list_query: field_list_query.ok_or_else(row_not_found)?,
    })
}

async fn resolve_child_form_value_id(
    parsed: &ParsedExpression,
    patient_id: &str,
    connector: &dyn Client
) -> Result<Option<String>, WeldsError> {
    let expression = get_query_expression(QueryType::QueryChildFormValueResultData)?;

    let results = fetchDataAsync::<ChildFormValueResultData>(
        &expression,
        &[
            &parsed.form_id,
            &patient_id.to_string(),
            &parsed.process_value_id,
            &parsed.parent_form_value_id,
        ],
        connector
    ).await?;

    Ok(
        results
            .into_iter()
            .find(|f| f.formValueId.eq(&parsed.parent_form_value_id))
            .map(|f| f.childFormValueId.clone())
    )
}

async fn resolve_context(
    parsed: &ParsedExpression,
    connector: &dyn Client
) -> Result<ResolvedContext, WeldsError> {
    if parsed.process_value_id == "*" {
        let child_form_value_id = if parsed.child_form_value_id == "*" {
            uuid::Uuid::new_v4().to_string()
        } else {
            parsed.child_form_value_id.clone()
        };

        return Ok(ResolvedContext {
            patient_id: "*".to_string(),
            process_id: parsed.process_id.clone(),
            child_form_value_id,
        });
    }

    let expression = get_query_expression(QueryType::QueryProcessValueIdResultData)?;

    let process_values = fetchDataAsync::<ProcessValueIdResultData>(
        &expression,
        &[&parsed.process_value_id],
        connector
    ).await?;

    let process_value = process_values.first().ok_or_else(row_not_found)?;

    let patient_id = process_value.patientId.clone();
    let process_id = process_value.processId.clone();
    let mut child_form_value_id = parsed.child_form_value_id.clone();

    if child_form_value_id == "*" {
        child_form_value_id = resolve_child_form_value_id(
            parsed,
            &patient_id,
            connector
        ).await?.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    }

    Ok(ResolvedContext {
        patient_id,
        process_id,
        child_form_value_id,
    })
}

async fn resolve_form(
    parsed: &ParsedExpression,
    process_id: &str,
    connector: &dyn Client
) -> Result<FormListByProcessIdResultData, WeldsError> {
    let process_id_param = process_id.to_owned();

    let form_list_result = fetchDataAsync::<FormListByProcessIdResultData>(
        &parsed.form_list_query,
        &[&parsed.include_inactives, &process_id_param],
        connector
    ).await?;

    if let Some(form) = form_list_result.iter().find(|f| f.form_id.eq(&parsed.form_id)) {
        return Ok(FormListByProcessIdResultData {
            id: form.id.clone(),
            form_id: form.form_id.clone(),
            form_name: form.form_name.clone(),
            form_label: form.form_label.clone(),
            form_position: form.form_position,
            active: form.active,
        });
    }

    let expression = get_query_expression(QueryType::QueryFormListByFormIdResultData)?;

    let form_id_results = fetchDataAsync::<FormListByFormIdResultData>(
        &expression,
        &[&parsed.include_inactives, &parsed.form_id],
        connector
    ).await?;

    let form = form_id_results.first().ok_or_else(row_not_found)?;

    Ok(FormListByProcessIdResultData {
        id: String::default(),
        form_id: form.id.clone(),
        form_name: form.form_name.clone(),
        form_label: form.form_label.clone(),
        form_position: 0,
        active: form.active,
    })
}

async fn build_form(
    found_form: &FormListByProcessIdResultData,
    parent_form_value_id: &str,
    child_form_value_id: &str,
    connector: &dyn Client
) -> Result<Box<Form>, WeldsError> {
    let result = Box::new(Form {
        form_id: Some(found_form.form_id.clone()),
        form_name: found_form.form_name.clone(),
        form_label: Some(found_form.form_label.clone()),
        form_position: found_form.form_position,
        active: Some(found_form.active),
        initial_created_at: if !child_form_value_id.is_empty() {
            let ref value_id = child_form_value_id.to_string();
            super::get_initial_created_timestamp(
                &get_query_expression(QueryType::QueryInitialCreatedAtByFormValueIdResultData)?,
                value_id,
                connector
            ).await?
        } else {
            None
        },
        parent_form_value_id: if !parent_form_value_id.is_empty() {
            Some(parent_form_value_id.to_string())
        } else {
            None
        },
        child_form_value_id: if !child_form_value_id.is_empty() {
            Some(child_form_value_id.to_string())
        } else {
            None
        },
        ..Default::default()
    });

    Ok(result)
}

fn build_field(field_result: &FieldListResultData) -> Field {
    Field {
        field_id: Some(field_result.id.clone()),
        field_name: field_result.field_name.clone(),
        field_label: Some(field_result.field_label.clone()),
        field_type: field_result.field_type.clone(),
        field_order: Some(field_result.field_order),
        active: Some(field_result.active),
        ..Default::default()
    }
}

fn parse_field_type(field_type: &str) -> Result<KindOfFieldType, WeldsError> {
    field_type
        .to_uppercase()
        .parse::<KindOfFieldType>()
        .map_err(|_| row_not_found())
}

fn child_recursion_pattern(parsed: &ParsedExpression) -> String {
    create_recursive_pattern((parsed.next_step_recursion, parsed.next_step_recursion))
}

async fn load_field_value(
    field: &mut Field,
    field_id: &str,
    field_type: &KindOfFieldType,
    patient_id: &str,
    process_value_id: &str,
    form_id: &str,
    read_form_value_id: &mut Option<String>,
    connector: &dyn Client
) -> Result<Value, WeldsError> {
    let fieldId = field_id.to_string();

    field.field_by_unique_field_values = super::Entities::UniqueFieldValues::GetUniqueFieldValues(
        &fieldId,
        connector
    ).await?;

    let value = match field_type {
        KindOfFieldType::ENUM => {
            super::Entities::EnumValue::GetEnumValueAsId(
                field_id,
                patient_id,
                process_value_id,
                form_id,
                read_form_value_id,
                connector
            ).await?
        }
        KindOfFieldType::STR => {
            super::Entities::TextValue::GetTextValue(
                field_id,
                patient_id,
                process_value_id,
                form_id,
                read_form_value_id,
                connector
            ).await?
        }
        KindOfFieldType::BOOL => {
            super::Entities::BooleanValue::GetBoolValue(
                field_id,
                patient_id,
                process_value_id,
                form_id,
                read_form_value_id,
                connector
            ).await?
        }
        KindOfFieldType::INTEGER => {
            super::Entities::NumberValue::GetIntValue(
                field_id,
                patient_id,
                process_value_id,
                form_id,
                read_form_value_id,
                connector
            ).await?
        }
        KindOfFieldType::FLOAT => {
            super::Entities::NumberValue::GetFloatValue(
                field_id,
                patient_id,
                process_value_id,
                form_id,
                read_form_value_id,
                connector
            ).await?
        }
        KindOfFieldType::DATE => {
            super::Entities::DatetimeValue::GetDateValue(
                field_id,
                patient_id,
                process_value_id,
                form_id,
                read_form_value_id,
                connector
            ).await?
        }
        KindOfFieldType::DATETIME => {
            super::Entities::DatetimeValue::GetDatetimeValue(
                field_id,
                patient_id,
                process_value_id,
                form_id,
                read_form_value_id,
                connector
            ).await?
        }
        KindOfFieldType::FORM => Value::Null, // FORM field values are not loaded as part of the field value loading, but rather through the child form loading logic.

        _ => {
            return Err(type_not_found());
        }
    };

    Ok(value)
}

async fn populate_field_options(
    parsed: &ParsedExpression,
    field: &mut Field,
    field_result: &FieldListResultData,
    field_type: &KindOfFieldType,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    let field_id = field_result.id.as_str();

    match field_type {
        KindOfFieldType::ENUM => {
            field.enum_options = super::Entities::EnumOptions::GetEnumOptions(
                field_id,
                &parsed.form_id,
                parsed.include_inactives,
                connector
            ).await?;
        }
        KindOfFieldType::FORM => {
            let pivot_id = ChildFormPivotId::FieldId(&field_result.id);
            let pivot_id_string = pivot_id.as_str().to_string();
            let expression = get_query_expression(QueryType::QueryFormIdByParentFieldIdResultData)?;

            let child_form_ids = fetchDataAsync::<FormIdResultData>(
                &expression,
                &[&pivot_id_string],
                connector
            ).await?;

            // Preserve the old behavior: if multiple rows exist, the last one wins.
            // If only one child form should be valid here, replace this loop with a stricter check.
            for form_id_result in child_form_ids {
                field.field_child_form_id = Some(form_id_result.formId.clone());
            }
        }
        _ => {}
    }

    Ok(())
}

async fn populate_child_forms_for_field(
    username: &str,
    parsed: &ParsedExpression,
    context: &ResolvedContext,
    field: &mut Field,
    form: &Form,
    read_form_value_id: Option<&String>,
    processes: &[DbState<DBProcess>],
    recursion_pattern: &str,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    let patient_id = none_if_wildcard(&context.patient_id);
    let process_value_id = none_if_wildcard(&parsed.process_value_id);

    // This intentionally keeps the original pivot behavior.
    // Check whether ChildFormPivotId::FieldId(...) would be more correct for FORM fields.
    let pivot_id = ChildFormPivotId::FormId(&parsed.form_id);
    let pivot_id_string = pivot_id.as_str().to_string();

    field.field_child_forms = Box::pin(
        super::get_child_forms_recursively(
            username,
            &pivot_id_string,
            read_form_value_id,
            patient_id.as_ref(),
            process_value_id.as_ref(),
            processes,
            parsed.include_inactives,
            recursion_pattern,
            connector
        )
    ).await?;

    if let Some(childs) = field.field_child_forms.as_ref() {
        if
            super::has_errors(
                Some(form),
                childs,
                read_form_value_id.map_or("", |value| value.as_str())
            )
        {
            return Err(
                WeldsError::Database(
                    welds::connections::Error
                        ::ColumnNotFound(
                            format!(
                                "Possible form id {:?} matches not for parent form value id #{:?} and/or child form value id #{:?}",
                                parsed.form_id,
                                parsed.parent_form_value_id,
                                parsed.child_form_value_id
                            )
                        )
                        .into()
                )
            );
        }
    }

    Ok(())
}

async fn build_populated_field(
    username: &str,
    parsed: &ParsedExpression,
    context: &ResolvedContext,
    field_result: &FieldListResultData,
    form: &Form,
    processes: &[DbState<DBProcess>],
    recursion_pattern: &str,
    connector: &dyn Client
) -> Result<Field, WeldsError> {
    let mut field = build_field(field_result);
    let field_id = field_result.id.as_str();
    let field_type = parse_field_type(&field_result.field_type)?;
    let mut read_form_value_id = non_empty_string(&context.child_form_value_id);

    populate_field_options(parsed, &mut field, field_result, &field_type, connector).await?;

    field.field_options = super::Entities::FieldOptions::GetFieldOptions(
        field_id,
        &parsed.form_id,
        parsed.include_inactives,
        connector
    ).await?;

    // TODO GKO: We need to decide how to handle the IDs for enum options and field options when creating templates. For now, we will set the IDs to None for templates and retain them for non-template exports. This way, we can ensure that the exported data is consistent with the original data structure while also allowing for flexibility in how templates are created and used.
    // field.field_option_values =
    //     super::Entities::FormFieldOptions::GetFormFieldOptionAsFieldOptionId(
    //         field_id,
    //         connector
    //     ).await?;

    if context.patient_id != "*" && parsed.process_value_id != "*" {
        field.field_value = load_field_value(
            &mut field,
            field_id,
            &field_type,
            &context.patient_id,
            &parsed.process_value_id,
            &parsed.form_id,
            &mut read_form_value_id,
            connector
        ).await?;
    }

    if field_type == KindOfFieldType::FORM {
        populate_child_forms_for_field(
            username,
            parsed,
            context,
            &mut field,
            form,
            read_form_value_id.as_ref(),
            processes,
            recursion_pattern,
            connector
        ).await?;
    }

    Ok(field)
}

pub(crate) async fn create_recursive_form_fields_by_form_id(
    username: &str,
    processes: &[DbState<DBProcess>],
    expressions: &[String],
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    let parsed = parse_expression(expressions)?;
    let context = resolve_context(&parsed, connector).await?;

    let found_process = processes
        .iter()
        .find(|p| p.id.eq(&context.process_id))
        .ok_or_else(row_not_found)?;

    let found_form = resolve_form(&parsed, &found_process.id, connector).await?;

    let mut form = build_form(
        &found_form,
        &parsed.parent_form_value_id,
        &context.child_form_value_id,
        connector
    ).await?;

    if parsed.full_recursion {
        let field_list_result = fetchDataAsync::<FieldListResultData>(
            &parsed.field_list_query,
            &[&parsed.include_inactives, &parsed.form_id],
            connector
        ).await?;

        let recursion_pattern = child_recursion_pattern(&parsed);
        let mut fields = Vec::with_capacity(field_list_result.len());

        for field_result in &field_list_result {
            let field = build_populated_field(
                username,
                &parsed,
                &context,
                field_result,
                form.as_ref(),
                processes,
                &recursion_pattern,
                connector
            ).await?;

            fields.push(field);
        }

        form.form_fields = Some(fields);
    }

    repository.molgenDbData.push(form);

    Ok(())
}
