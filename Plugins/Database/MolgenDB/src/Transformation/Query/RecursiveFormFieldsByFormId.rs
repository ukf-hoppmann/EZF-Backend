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
    Transformation::Query::{ GetChildFormsRecursivly, parse_bool_flag, row_not_found },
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

fn parse_expression(expressions: &[String]) -> Result<ParsedExpression, WeldsError> {
    let first = expressions.first().ok_or_else(row_not_found)?;
    let (left, right) = first.split_once(':').ok_or_else(row_not_found)?;

    let mut parts = right.split(':');

    let parent_form_value_id = parts.next().ok_or_else(row_not_found)?.trim().to_lowercase();
    let child_form_value_id = parts.next().ok_or_else(row_not_found)?.trim().to_lowercase();
    let include_inactives_raw = parts.next().ok_or_else(row_not_found)?.trim().to_string();
    let include_inactives = parse_bool_flag(&include_inactives_raw);

    let sql_scripts = (0..2)
        .map(|_| parts.next().ok_or_else(row_not_found).map(str::to_string))
        .collect::<Result<Vec<String>, _>>()?;

    let mut form_list_query = None;
    let mut field_list_query = None;

    for script in sql_scripts {
        if let Ok(query_type) = script.parse::<QueryType>() {
            match query_type {
                QueryType::QueryFormListByProcessIdResultData => {
                    form_list_query = Some(GetQueryExpression(&script).ok_or_else(row_not_found)?);
                }
                QueryType::QueryFieldListResultData => {
                    field_list_query = Some(GetQueryExpression(&script).ok_or_else(row_not_found)?);
                }
                _ => {}
            }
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

async fn load_field_value(
    field_type: KindOfFieldType,
    field_id: &str,
    patient_id: &str,
    process_value_id: &str,
    form_id: &str,
    read_form_value_id: &mut Option<String>,
    connector: &dyn Client
) -> Result<Value, WeldsError> {
    let ref form_id = form_id.to_string();
    let ref field_id = field_id.to_string();
    let ref patient_id = patient_id.to_string();
    let ref process_value_id = process_value_id.to_string();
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

    let form_list_result = fetchDataAsync::<FormListByProcessIdResultData>(
        &parsed.form_list_query,
        &[&parsed.include_inactives, &found_process.id],
        connector
    ).await?;

    let found_form = if
        let Some(form) = form_list_result.iter().find(|f| f.form_id.eq(&parsed.form_id))
    {
        FormListByProcessIdResultData {
            id: form.id.clone(),
            form_id: form.form_id.clone(),
            form_name: form.form_name.clone(),
            form_label: form.form_label.clone(),
            form_position: form.form_position,
            active: form.active,
        }
    } else {
        let expression = GetQueryExpression(
            &QueryType::QueryFormListByFormIdResultData.to_string()
        ).ok_or_else(row_not_found)?;

        let form_id_results = fetchDataAsync::<FormListByFormIdResultData>(
            &expression,
            &[&parsed.include_inactives, &parsed.form_id],
            connector
        ).await?;

        let form = form_id_results.first().ok_or_else(row_not_found)?;

        FormListByProcessIdResultData {
            id: String::default(),
            form_id: form.id.clone(),
            form_name: form.form_name.clone(),
            form_label: form.form_label.clone(),
            form_position: 0,
            active: form.active,
        }
    };

    let mut form = Form::default();
    form.form_id = Some(found_form.form_id.clone());
    form.form_name = found_form.form_name.clone();
    form.form_label = Some(found_form.form_label.clone());
    form.form_position = found_form.form_position;
    form.parent_form_value_id = Some(parsed.parent_form_value_id.clone());
    form.child_form_value_id = Some(context.child_form_value_id.clone());
    form.active = Some(found_form.active);

    if parsed.full_recursion {
        let field_list_result = fetchDataAsync::<FieldListResultData>(
            &parsed.field_list_query,
            &[&parsed.include_inactives, &parsed.form_id],
            connector
        ).await?;

        let mut fields = Vec::with_capacity(field_list_result.len());

        for field_result in &field_list_result {
            let mut field = Field::default();
            field.field_id = Some(field_result.id.clone());
            field.field_name = field_result.field_name.clone();
            field.field_label = Some(field_result.field_label.clone());
            field.field_type = field_result.field_type.clone();
            field.field_order = Some(field_result.field_order);
            field.active = Some(field_result.active);
            field.field_mandatory = Some(field_result.field_mandatory);

            let field_type = field.field_type
                .to_uppercase()
                .parse::<KindOfFieldType>()
                .map_err(|_| row_not_found())?;

            let mut read_form_value_id = Some(context.child_form_value_id.clone());
            let ref field_id = field.field_id.as_deref().ok_or_else(row_not_found)?.to_string();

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
                }
                _ => {}
            }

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
                if let Some(form_value_id) = read_form_value_id.as_ref() {
                    let child_full_recursion = parsed.next_step_recursion;
                    let recursion_pattern = create_recursive_pattern((
                        child_full_recursion,
                        parsed.next_step_recursion,
                    ));

                    field.child_forms = Box::pin(
                        GetChildFormsRecursivly(
                            username,
                            &parsed.form_id,
                            form_value_id,
                            &context.patient_id,
                            &parsed.process_value_id,
                            processes,
                            parsed.include_inactives,
                            &recursion_pattern,
                            connector
                        )
                    ).await?;

                    if let Some(childs) = field.child_forms.as_ref() {
                        if
                            crate::Transformation::Query::HasErrors(
                                Some(&form),
                                childs,
                                form_value_id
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
                }
            }

            fields.push(field);
        }

        form.form_fields = Some(fields);
    }

    repository.molgenDbData.push(Box::new(form));
    Ok(())
}
