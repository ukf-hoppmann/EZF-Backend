/// Creates recursive form fields by form ID, populating the repository with form and field data
/// according to the provided expressions and process context.
///
/// This function parses the given expressions to determine the recursion pattern, process and form
/// identifiers, and query scripts. It then resolves the context (such as patient and process IDs),
/// locates the relevant process and form, and constructs a form structure. If full recursion is
/// enabled, it fetches the list of fields for the form, populates each field with its options and
/// values (including handling child forms recursively for fields of type `FORM`), and attaches the
/// fields to the form. The fully constructed form is then pushed into the repository's data store.
///
/// # Arguments
///
/// * `username` - The name of the user performing the operation.
/// * `processes` - A slice of available process states to search for the relevant process.
/// * `expressions` - A slice of string expressions that define the recursion and query parameters.
/// * `repository` - A mutable reference to the core data repository where the form data will be stored.
/// * `connector` - A database client used for fetching data asynchronously.
///
/// # Returns
///
/// Returns `Ok(())` if the operation succeeds, or a `WeldsError` if any step fails (such as missing data,
/// query errors, or mismatched form/field identifiers).
///
/// # Errors
///
/// Returns an error if:
/// - The expressions cannot be parsed or are incomplete.
/// - The required process or form cannot be found.
/// - Database queries fail or return no results.
/// - There are mismatches in form/field relationships during recursion.
///
/// # Example
///
/// ```ignore
/// let result = CreateRecursiveFormFieldsByFormId(
///     "user1",
///     &processes,
///     &expressions,
///     &mut repository,
///     connector
/// ).await;
/// assert!(result.is_ok());
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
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

fn none_if_wildcard(value: &String) -> Option<&String> {
    (value != "*").then_some(value)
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

    let params: Vec<_> = left.split(';').map(str::trim).collect();

    if params.len() != 4 {
        return Err(row_not_found());
    }

    let (full_recursion, next_step_recursion) = params[0]
        .split_once(',')
        .map(|(a, b)| {
            (a.trim().eq_ignore_ascii_case("true"), b.trim().eq_ignore_ascii_case("true"))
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

        let process_value = process_values.first().ok_or_else(row_not_found)?;

        patient_id = process_value.patientId.clone();
        process_id = process_value.processId.clone();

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
    field_type: &KindOfFieldType,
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
            field.field_options = super::Entities::FieldOptions::GetFieldOptions(
                field_id,
                &parsed.form_id,
                parsed.include_inactives,
                connector
            ).await?;

            let pivot_id = ChildFormPivotId::FieldId(&field_result.id);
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

    let pivot_id = ChildFormPivotId::FormId(&parsed.form_id);
    let pivot_id_string = pivot_id.as_str().to_string();

    field.field_child_forms = Box::pin(
        GetChildFormsRecursivly(
            username,
            &pivot_id_string,
            read_form_value_id,
            patient_id,
            process_value_id,
            processes,
            parsed.include_inactives,
            recursion_pattern,
            connector
        )
    ).await?;

    if let Some(childs) = field.field_child_forms.as_ref() {
        if
            crate::Transformation::Query::HasErrors(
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

            let mut read_form_value_id = (!context.child_form_value_id.is_empty()).then(||
                context.child_form_value_id.clone()
            );

            populate_field_options(
                &parsed,
                &mut field,
                field_result,
                &field_type,
                connector
            ).await?;

            if context.patient_id != "*" && parsed.process_value_id != "*" {
                field.field_value = load_field_value(
                    &field_type,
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
                    form.as_ref(),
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
