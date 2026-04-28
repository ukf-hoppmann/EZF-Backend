/// Asynchronously creates and populates recursive form fields for a given form ID, using provided process and expression data.
///
/// This function parses the input `expressions` to extract parameters such as parent and child form value IDs, SQL script types,
/// and flags for including inactive records. It then queries the database for process, form, and field information, and
/// recursively populates form fields with their corresponding values and options (including enumerations and child forms).
///
/// The resulting form and its fields are pushed into the provided `repository`.
///
/// # Arguments
///
/// * `username` - The name of the user performing the operation.
/// * `processes` - A vector of database process states to search for the relevant process.
/// * `expressions` - A vector of strings containing encoded parameters and query types.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting form data will be stored.
/// * `connector` - A reference to a database client for executing queries.
///
/// # Returns
///
/// * `Ok(())` if the operation is successful and the form is found and populated.
/// * `Err(WeldsError)` if any step fails, such as missing data or database errors.
///
/// # Errors
///
/// Returns `WeldsError::RowNowFound` if the form or required data cannot be found.
/// Returns other `WeldsError` variants for database or parsing errors.
///
/// # Example
///
/// ```ignore
/// let result = CreateRecursiveFormFieldsByFormId(
///     "user1",
///     &processes,
///     &expressions,
///     &mut repository,
///     &connector,
/// ).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        KindOfFieldType,
        Scheme::{
            ChildFormValueResultData,
            FieldListResultData,
            FormListByFormIdResultData,
            FormListByProcessIdResultData,
            ProcessValueIdResultData,
        },
        process::DBProcess,
    },
    Transformation::Query::{
        ChildFormPivotId,
        GetChildFormsRecursivly,
        parse_bool_flag,
        row_not_found,
    },
};

use Common::{ Database::MsSqlWorker::fetchDataAsync, Helper::Functions::create_recursive_pattern };

use Entities::{
    Data::{ FieldCore::Field, FormCore::Form },
    Repositories::CoreDataRepository::CoreDataRepository,
};

use Infrastructure::Datasource::QueryType;
use serde_json::Value;
use welds::{ Client, WeldsError, state::DbState };

struct ParsedExpression {
    full_recursion: bool,
    next_step_recursion: bool,
    process_value_id: String,
    process_id: String,
    form_id: String, // if template it is the field id of the parent form, if process it is the form id of the parent form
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

fn parse_expression(expressions: &[String]) -> Result<ParsedExpression, WeldsError> {
    let first = expressions.first().ok_or_else(row_not_found)?;
    let (left, right) = first.split_once(':').ok_or_else(row_not_found)?;

    let mut parts = right.split(':');

    let parent_form_value_id = parts.next().ok_or_else(row_not_found)?.trim().to_lowercase();

    let child_form_value_id = parts.next().ok_or_else(row_not_found)?.trim().to_lowercase();

    let include_inactives_raw = parts.next().ok_or_else(row_not_found)?.trim().to_string();

    let include_inactives = parse_bool_flag(&include_inactives_raw);

    let script_a = parts.next().ok_or_else(row_not_found)?;
    let script_b = parts.next().ok_or_else(row_not_found)?;

    let mut form_list_query = None;
    let mut field_list_query = None;

    for script in [script_a, script_b] {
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

    let binding = left.to_lowercase();
    let params: Vec<_> = binding.split(';').map(str::trim).collect();

    if params.len() != 4 {
        return Err(row_not_found());
    }

    let (full_recursion, next_step_recursion) = params[0]
        .split_once(',')
        .map(|(a, b)| {
            (a.trim().parse::<bool>().unwrap_or(false), b.trim().parse::<bool>().unwrap_or(false))
        })
        .unwrap_or((false, false));

    Ok(ParsedExpression {
        full_recursion,
        next_step_recursion,
        process_value_id: params[1].to_string(),
        process_id: params[2].to_string(),
        form_id: params[3].to_string(),
        parent_form_value_id,
        child_form_value_id,
        include_inactives,
        form_list_query: form_list_query.ok_or_else(row_not_found)?,
        field_list_query: field_list_query.ok_or_else(row_not_found)?,
    })
}

async fn resolve_context(
    parsed: &ParsedExpression,
    connector: &dyn Client
) -> Result<ResolvedContext, WeldsError> {
    let mut patient_id = "*".to_string();
    let mut process_id = parsed.process_id.clone();
    let mut child_form_value_id = parsed.child_form_value_id.clone();

    if parsed.process_value_id != "*" {
        let expression = GetQueryExpression(
            &QueryType::QueryProcessValueIdResultData.to_string()
        ).ok_or_else(row_not_found)?;

        let process_values = fetchDataAsync::<ProcessValueIdResultData>(
            &expression,
            &[&parsed.process_value_id],
            connector
        ).await?;

        if let Some(process_value) = process_values.first() {
            patient_id = process_value.patientId.clone();
            process_id = process_value.processId.clone();
        }

        if child_form_value_id == "*" {
            let expression = GetQueryExpression(
                &QueryType::QueryChildFormValueResultData.to_string()
            ).ok_or_else(row_not_found)?;

            let results = fetchDataAsync::<ChildFormValueResultData>(
                &expression,
                &[
                    &parsed.form_id,
                    &patient_id,
                    &parsed.process_value_id,
                    &parsed.parent_form_value_id,
                ],
                connector
            ).await?;

            if
                let Some(found) = results
                    .into_iter()
                    .find(|f| f.formValueId.eq(&parsed.parent_form_value_id))
            {
                child_form_value_id = found.childFormValueId.clone();
            }
        }
    }

    if child_form_value_id == "*" {
        child_form_value_id = uuid::Uuid::new_v4().to_string();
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
    let form_list_result = fetchDataAsync::<FormListByProcessIdResultData>(
        &parsed.form_list_query,
        &[&parsed.include_inactives, &process_id.to_string()],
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

    let expression = GetQueryExpression(
        &QueryType::QueryFormListByFormIdResultData.to_string()
    ).ok_or_else(row_not_found)?;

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

fn build_form(
    found_form: &FormListByProcessIdResultData,
    parent_form_value_id: &str,
    child_form_value_id: &str
) -> Box<Form> {
    let mut form = Box::new(Form::default());

    form.form_id = Some(found_form.form_id.clone());
    form.form_name = found_form.form_name.clone();
    form.form_label = Some(found_form.form_label.clone());
    form.form_position = found_form.form_position;
    form.active = Some(found_form.active);

    if !parent_form_value_id.is_empty() {
        form.parent_form_value_id = Some(parent_form_value_id.to_string());
    }

    if !child_form_value_id.is_empty() {
        form.child_form_value_id = Some(child_form_value_id.to_string());
    }

    form
}

fn build_field(field_result: &FieldListResultData) -> Field {
    let mut field = Field::default();

    field.field_id = Some(field_result.id.clone());
    field.field_name = field_result.field_name.clone();
    field.field_label = Some(field_result.field_label.clone());
    field.field_type = field_result.field_type.clone();
    field.field_order = Some(field_result.field_order);
    field.active = Some(field_result.active);
    field.field_mandatory = Some(field_result.field_mandatory);

    field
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
    field_type: KindOfFieldType,
    field_id: &str,
    patient_id: &str,
    process_value_id: &str,
    form_id: &str,
    read_form_value_id: &mut Option<String>,
    connector: &dyn Client
) -> Result<Value, WeldsError> {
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
        KindOfFieldType::FORM => {
            super::Entities::FieldOptionValue::GetFieldOptionAsId(field_id, connector).await?
        }
        _ => {
            return Err(row_not_found());
        }
    };

    Ok(value)
}

async fn populate_field_options(
    username: &str,
    parsed: &ParsedExpression,
    found_process: &DbState<DBProcess>,
    field: &mut Field,
    field_result: &FieldListResultData,
    field_type: KindOfFieldType,
    processes: &[DbState<DBProcess>],
    recursion_pattern: &str,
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
            field.field_options = super::Entities::FieldOptions::GetFieldOptions(
                field_id,
                &parsed.form_id,
                parsed.include_inactives,
                connector
            ).await?;

            if parsed.process_value_id == "*" {
                // is template query, so we need to fetch child forms for all possible process values
                let process_id = Some(found_process.id.clone());
                let pivot_id = ChildFormPivotId::FieldId(&field_result.id);
                let pivot_id_string = pivot_id.as_str().to_string();

                field.child_forms = Box::pin(
                    GetChildFormsRecursivly(
                        username,
                        &pivot_id_string,
                        None,
                        None,
                        process_id.as_ref(),
                        processes,
                        parsed.include_inactives,
                        recursion_pattern,
                        connector
                    )
                ).await?;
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
    form: &Box<Form>,
    read_form_value_id: Option<&String>,
    processes: &[DbState<DBProcess>],
    recursion_pattern: &str,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    let patient_id = if context.patient_id != "*" {
        Some(context.patient_id.clone())
    } else {
        None
    };

    let process_value_id = if parsed.process_value_id != "*" {
        Some(parsed.process_value_id.clone())
    } else {
        None
    };

    let form_value_id = if read_form_value_id.is_some() {
        Some(read_form_value_id.unwrap().clone())
    } else {
        None
    };

    let pivot_id = ChildFormPivotId::FormId(&parsed.form_id);
    let pivot_id_string = pivot_id.as_str().to_string();

    field.child_forms = Box::pin(
        GetChildFormsRecursivly(
            username,
            &pivot_id_string,
            form_value_id.as_ref(),
            patient_id.as_ref(),
            process_value_id.as_ref(),
            processes,
            parsed.include_inactives,
            recursion_pattern,
            connector
        )
    ).await?;

    if let Some(childs) = field.child_forms.as_ref() {
        if
            crate::Transformation::Query::HasErrors(
                Some(form),
                childs,
                &form_value_id.unwrap_or(String::default())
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

#[allow(unused)]
pub(crate) async fn CreateRecursiveFormFieldsByFormId(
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
        &context.child_form_value_id
    );

    if parsed.full_recursion {
        let field_list_result = fetchDataAsync::<FieldListResultData>(
            &parsed.field_list_query,
            &[&parsed.include_inactives, &parsed.form_id],
            connector
        ).await?;

        let recursion_pattern = child_recursion_pattern(&parsed);
        let mut fields = Vec::with_capacity(field_list_result.len());

        for field_result in &field_list_result {
            let mut field = build_field(field_result);
            let field_id = field_result.id.as_str();
            let field_type = parse_field_type(&field_result.field_type)?;

            let mut read_form_value_id = if !context.child_form_value_id.is_empty() {
                Some(context.child_form_value_id.clone())
            } else {
                None
            };

            populate_field_options(
                username,
                &parsed,
                found_process,
                &mut field,
                field_result,
                field_type,
                processes,
                &recursion_pattern,
                connector
            ).await?;

            if context.patient_id != "*" && !parsed.process_value_id.is_empty() {
                field.field_value = load_field_value(
                    field_type,
                    field_id,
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
                    &parsed,
                    &context,
                    &mut field,
                    &form,
                    read_form_value_id.as_ref(),
                    processes,
                    &recursion_pattern,
                    connector
                ).await?;
            }

            fields.push(field);
        }

        form.form_fields = Some(fields);
    }

    repository.molgenDbData.push(form);

    Ok(())
}
