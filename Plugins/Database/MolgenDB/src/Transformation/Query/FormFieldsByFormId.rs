/// Asynchronously creates and populates form fields for a given form ID, based on provided expressions and process data.
///
/// This function parses the input `expressions` to extract query parameters and SQL script identifiers,
/// retrieves relevant form, field, and value data from the database, and constructs a `Form` object with its associated fields.
/// It handles various field types (e.g., ENUM, STR, BOOL, INTEGER, FLOAT, DATE, DATETIME, FORM), fetching their values and options as needed.
/// For fields of type `FORM`, it also recursively retrieves child forms if applicable.
///
/// # Arguments
///
/// * `username` - The name of the user performing the operation.
/// * `processes` - A slice of `DbState<DBProcess>` representing available processes.
/// * `expressions` - A slice of strings containing the query expressions and parameters.
/// * `repository` - A mutable reference to the `CoreDataRepository` where the resulting form will be stored.
/// * `connector` - A reference to the database client used for executing queries.
///
/// # Returns
///
/// Returns `Ok(())` if the operation is successful, or a `WeldsError` if any step fails (e.g., missing data, query errors).
///
/// # Errors
///
/// Returns `WeldsError::RowNowFound` or other `WeldsError` variants if required data is missing or if database operations fail.
///
/// # Example
///
/// ```ignore
/// let result = CreateFormFieldsByFormId(
///     "user1",
///     &processes,
///     &expressions,
///     &mut repository,
///     connector
/// ).await;
/// ```
use crate::InternalData::Scheme::FormValueIdResultData;
use crate::Transformation::Query::{ GetChildFormsRecursivly, row_not_found };
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        process::DBProcess,
        KindOfFieldType,
        Scheme::{ FieldListResultData, FormListByProcessIdResultData, ProcessValueIdResultData },
    },
};
use welds::{ state::DbState, Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{ FieldCore::Field, FormCore::Form },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

pub(crate) async fn CreateFormFieldsByFormId(
    username: &str,
    processes: &[DbState<DBProcess>],
    expressions: &[String],
    repository: &mut CoreDataRepository,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    let first_expression = expressions.first().ok_or(WeldsError::RowNowFound)?;

    let (left_part, right_part) = first_expression.split_once(':').ok_or(WeldsError::RowNowFound)?;

    let (include_inactives_part, scripts_part) = right_part
        .split_once(':')
        .ok_or(WeldsError::RowNowFound)?;

    let sql_scripts: Vec<&str> = scripts_part.split(':').collect();
    let include_inactives = include_inactives_part.contains("true");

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

    let params: Vec<&str> = left_part
        .split(';')
        .map(|s| s.trim())
        .collect();
    if params.len() != 4 {
        return Err(WeldsError::RowNowFound);
    }

    let recursion_pattern = params[0].to_lowercase();
    let process_value_id = params[1].to_lowercase();
    let mut process_id = params[2].to_lowercase();
    let form_id = params[3].to_lowercase();

    let mut patient_id = "*".to_string();
    let mut form_value_id: Option<String> = None;

    if process_value_id != "*" {
        let process_value_expression = GetQueryExpression(
            &QueryType::QueryProcessValueIdResultData.to_string()
        ).ok_or(WeldsError::RowNowFound)?;

        let process_values = fetchDataAsync::<ProcessValueIdResultData>(
            &process_value_expression,
            &[&process_value_id],
            connector
        ).await?;

        if let Some(process_value) = process_values.first() {
            patient_id = process_value.patientId.clone();
            process_id = process_value.processId.clone();

            let form_value_expression = GetQueryExpression(
                &QueryType::QueryFormValueIdResultData.to_string()
            ).ok_or(WeldsError::RowNowFound)?;

            let form_value_results = fetchDataAsync::<FormValueIdResultData>(
                &form_value_expression,
                &[&patient_id, &process_value_id, &form_id],
                connector
            ).await?;

            form_value_id = form_value_results.first().map(|r| r.id.clone());
        }
    }

    let found_process = processes
        .iter()
        .find(|p| p.id == process_id)
        .ok_or(WeldsError::RowNowFound)?;

    let form_list_result = fetchDataAsync::<FormListByProcessIdResultData>(
        &form_list_query.ok_or_else(row_not_found)?,
        &[&include_inactives, &found_process.id],
        connector
    ).await?;

    let found_form = form_list_result
        .iter()
        .find(|f| f.form_id == form_id)
        .ok_or(WeldsError::RowNowFound)?;

    let field_list_result = fetchDataAsync::<FieldListResultData>(
        &field_list_query.ok_or_else(row_not_found)?,
        &[&include_inactives, &form_id],
        connector
    ).await?;

    let mut form = Box::new(Form::default());
    form.form_id = Some(found_form.form_id.clone());
    form.form_name = found_form.form_name.clone();
    form.form_label = Some(found_form.form_label.clone());
    form.form_position = found_form.form_position;
    form.active = Some(found_form.active);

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

        let ref field_id = field.field_id.as_deref().ok_or(WeldsError::RowNowFound)?.to_string();
        let field_type = field.field_type
            .to_uppercase()
            .parse::<KindOfFieldType>()
            .map_err(|_| WeldsError::RowNowFound)?;

        if field_type == KindOfFieldType::ENUM {
            field.enum_options = super::Entities::EnumOptions::GetEnumOptions(
                field_id,
                &form_id,
                include_inactives,
                connector
            ).await?;
        } else if field_type == KindOfFieldType::FORM {
            field.field_options = super::Entities::FieldOptions::GetFieldOptions(
                field_id,
                &form_id,
                include_inactives,
                connector
            ).await?;
        }

        if patient_id != "*" && process_value_id != "*" {
            match field_type {
                KindOfFieldType::ENUM => {
                    field.field_value = super::Entities::EnumValue::GetEnumValueAsId(
                        field_id,
                        &patient_id,
                        &process_value_id,
                        &form_id,
                        &mut form_value_id,
                        connector
                    ).await?;
                }
                KindOfFieldType::STR => {
                    field.field_value = super::Entities::TextValue::GetTextValue(
                        field_id,
                        &patient_id,
                        &process_value_id,
                        &form_id,
                        &mut form_value_id,
                        connector
                    ).await?;
                }
                KindOfFieldType::BOOL => {
                    field.field_value = super::Entities::BooleanValue::GetBoolValue(
                        field_id,
                        &patient_id,
                        &process_value_id,
                        &form_id,
                        &mut form_value_id,
                        connector
                    ).await?;
                }
                KindOfFieldType::INTEGER => {
                    field.field_value = super::Entities::NumberValue::GetIntValue(
                        field_id,
                        &patient_id,
                        &process_value_id,
                        &form_id,
                        &mut form_value_id,
                        connector
                    ).await?;
                }
                KindOfFieldType::FLOAT => {
                    field.field_value = super::Entities::NumberValue::GetFloatValue(
                        field_id,
                        &patient_id,
                        &process_value_id,
                        &form_id,
                        &mut form_value_id,
                        connector
                    ).await?;
                }
                KindOfFieldType::DATE => {
                    field.field_value = super::Entities::DatetimeValue::GetDateValue(
                        field_id,
                        &patient_id,
                        &process_value_id,
                        &form_id,
                        &mut form_value_id,
                        connector
                    ).await?;
                }
                KindOfFieldType::DATETIME => {
                    field.field_value = super::Entities::DatetimeValue::GetDatetimeValue(
                        field_id,
                        &patient_id,
                        &process_value_id,
                        &form_id,
                        &mut form_value_id,
                        connector
                    ).await?;
                }
                KindOfFieldType::FORM => {
                    field.field_value = super::Entities::FieldOptionValue::GetFieldOptionAsId(
                        field_id,
                        connector
                    ).await?;

                    if let Some(current_form_value_id) = form_value_id.as_ref() {
                        field.child_forms = GetChildFormsRecursivly(
                            username,
                            &form_id,
                            current_form_value_id,
                            &patient_id,
                            &process_value_id,
                            processes,
                            include_inactives,
                            &recursion_pattern,
                            connector
                        ).await?;

                        if let Some(childs) = field.child_forms.as_ref() {
                            let parent_form = None;

                            if
                                crate::Transformation::Query::HasErrors(
                                    parent_form,
                                    childs,
                                    current_form_value_id
                                )
                            {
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
                        }
                    }
                }
                _ => {
                    return Err(WeldsError::RowNowFound);
                }
            }
        }

        fields.push(field);
    }

    form.form_fields = Some(fields);
    repository.molgenDbData.push(form);

    Ok(())
}
