/// Asynchronously creates and populates form fields for a given form ID, including their values and options,
/// and pushes the resulting `Form` object into the provided repository.
///
/// # Arguments
///
/// * `username` - The username of the current user, used for context in recursive child form retrieval.
/// * `processes` - A vector of database process states, used to find the relevant process for the form.
/// * `expressions` - A vector of query expression strings, used to determine SQL scripts and parameters.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting form will be stored.
/// * `connector` - A reference to a database client for executing queries.
///
/// # Returns
///
/// * `Ok(())` if the form fields are successfully created and added to the repository.
/// * `Err(WeldsError)` if any step in the process fails, such as missing data, query errors, or invalid parameters.
///
/// # Errors
///
/// Returns a `WeldsError` if:
/// - The required process or form cannot be found.
/// - Database queries fail or return unexpected results.
/// - There are issues with parsing or handling field types or values.
/// - Child forms retrieval fails or returns inconsistent data.
///
/// # Details
///
/// - Parses the `expressions` to extract SQL scripts and parameters.
/// - Retrieves process and form information from the database.
/// - For each field in the form, fetches its metadata, options (for enumerations and form fields),
///   and current value (if applicable).
/// - Handles different field types, including enumerations, text, boolean, integer, float, date, and datetime.
/// - For fields of type `FORM`, recursively retrieves child forms and validates their existence.
/// - Populates the `Form` object with all fields and their data, then adds it to the repository.
///
/// # Example
///
/// ```rust
/// // Usage example (assuming all dependencies and context are set up):
/// let result = CreateFormFieldsByFormId(
///     "user1",
///     &processes,
///     &expressions,
///     &mut repository,
///     connector,
/// ).await;
/// ```
use crate::InternalData::Scheme::FormValueIdResultData;
use crate::Transformation::Query::GetChildFormsRecursivly;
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
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let parameter = first.1.split_once(':');
    let sqlScripts: Vec<_> = parameter.as_ref().unwrap().1.split(':').collect();
    let includeInactives = parameter.as_ref().unwrap().0.contains(true.to_string().as_str());

    let mut formlistExpression = String::default();
    let mut fieldlistExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<QueryType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                QueryType::QueryFormListByProcessIdResultData => {
                    formlistExpression = GetQueryExpression(expression).unwrap();
                }
                QueryType::QueryFieldListResultData => {
                    fieldlistExpression = GetQueryExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let paramStr = first.0.to_lowercase().trim().to_string();
    let params: Vec<_> = paramStr.split(';').collect();
    if 4 == params.len() {
        let full_recursion = params[0]
            .trim()
            .to_lowercase()
            .to_string()
            .parse::<bool>()
            .unwrap_or(false);
        let mut patientId = "*".to_string();
        let processValueId = params[1].trim().to_lowercase().to_string();
        let mut processId = params[2].trim().to_lowercase().to_string();
        let formId = params[3].trim().to_lowercase().to_string();
        let mut formValueId = None;

        if processValueId != "*" {
            let expression = GetQueryExpression(
                &QueryType::QueryProcessValueIdResultData.to_string()
            ).unwrap();
            let processValues = fetchDataAsync::<ProcessValueIdResultData>(
                &expression,
                &[&processValueId],
                connector
            ).await?;

            if !processValues.is_empty() {
                let processValue = processValues.first().unwrap();
                patientId = processValue.patientId.clone();
                processId = processValue.processId.clone();

                let expression = GetQueryExpression(
                    &QueryType::QueryFormValueIdResultData.to_string()
                ).unwrap();
                let formValueIdResults = fetchDataAsync::<FormValueIdResultData>(
                    &expression,
                    &[&patientId, &processValueId, &formId],
                    connector
                ).await?;
                if !formValueIdResults.is_empty() {
                    formValueId = Some(formValueIdResults.first().unwrap().id.clone());
                }
            }
        }

        let foundProcessOption = processes.iter().find(|s| s.id.eq(&processId));
        if let Some(foundProcess) = foundProcessOption {
            let formListResult = fetchDataAsync::<FormListByProcessIdResultData>(
                &formlistExpression,
                &[&includeInactives, &foundProcess.id],
                connector
            ).await?;

            let foundFormOption = formListResult.iter().find(|s| s.form_id.eq(&formId));
            if let Some(foundForm) = foundFormOption {
                let mut form = Box::new(Form::default());
                form.form_id = Some(foundForm.form_id.clone());
                form.form_name = foundForm.form_name.clone();
                form.form_label = Some(foundForm.form_label.clone());
                form.form_position = foundForm.form_position;
                form.active = Some(foundForm.active);
                let mut fields = Vec::default();
                let fieldListResult = fetchDataAsync::<FieldListResultData>(
                    &fieldlistExpression,
                    &[&includeInactives, &formId],
                    connector
                ).await?;

                for fieldResult in fieldListResult.iter() {
                    let mut field = Field::default();
                    field.field_id = Some(fieldResult.id.clone());
                    field.field_name = fieldResult.field_name.clone();
                    field.field_label = Some(fieldResult.field_label.clone());
                    field.field_type = fieldResult.field_type.clone();
                    field.field_order = Some(fieldResult.field_order);
                    field.active = Some(fieldResult.active);
                    field.field_mandatory = Some(fieldResult.field_mandatory);
                    let fieldTypeResult = field.field_type
                        .to_uppercase()
                        .parse::<KindOfFieldType>();
                    let fieldType = fieldTypeResult.unwrap();

                    // get options for enumerations
                    let fieldId = field.field_id.as_ref().unwrap();
                    if KindOfFieldType::ENUM == fieldType {
                        field.enum_options = super::Entities::EnumOptions::GetEnumOptions(
                            fieldId,
                            &formId,
                            includeInactives,
                            connector
                        ).await?;
                    } else if KindOfFieldType::FORM == fieldType {
                        field.field_options = super::Entities::FieldOptions::GetFieldOptions(
                            fieldId,
                            &formId,
                            includeInactives,
                            connector
                        ).await?;
                    }

                    // get values from database
                    if patientId != "*" && !processValueId.is_empty() {
                        match fieldType {
                            KindOfFieldType::ENUM => {
                                field.field_value = super::Entities::EnumValue::GetEnumValueAsId(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &mut formValueId,
                                    connector
                                ).await?;
                            }
                            KindOfFieldType::STR => {
                                field.field_value = super::Entities::TextValue::GetTextValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &mut formValueId,
                                    connector
                                ).await?;
                            }
                            KindOfFieldType::BOOL => {
                                field.field_value = super::Entities::BooleanValue::GetBoolValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &mut formValueId,
                                    connector
                                ).await?;
                            }
                            KindOfFieldType::INTEGER => {
                                field.field_value = super::Entities::NumberValue::GetIntValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &mut formValueId,
                                    connector
                                ).await?;
                            }
                            KindOfFieldType::FLOAT => {
                                field.field_value = super::Entities::NumberValue::GetFloatValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &mut formValueId,
                                    connector
                                ).await?;
                            }
                            KindOfFieldType::DATE => {
                                field.field_value = super::Entities::DatetimeValue::GetDateValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &mut formValueId,
                                    connector
                                ).await?;
                            }
                            KindOfFieldType::DATETIME => {
                                field.field_value =
                                    super::Entities::DatetimeValue::GetDatetimeValue(
                                        fieldId,
                                        &patientId,
                                        &processValueId,
                                        &formId,
                                        &mut formValueId,
                                        connector
                                    ).await?;
                            }
                            KindOfFieldType::FORM => {
                                field.field_value =
                                    super::Entities::FieldOptionValue::GetFieldOptionAsId(
                                        fieldId,
                                        connector
                                    ).await?;

                                if let Some(formValueId) = formValueId.as_ref() {
                                    field.child_forms = GetChildFormsRecursivly(
                                        username,
                                        &formId,
                                        formValueId,
                                        &patientId,
                                        &processValueId,
                                        processes,
                                        includeInactives,
                                        full_recursion,
                                        connector
                                    ).await?;

                                    if let Some(childs) = field.child_forms.as_ref() {
                                        let parentForm = None;

                                        if
                                            crate::Transformation::Query::HasErrors(
                                                parentForm,
                                                childs,
                                                formValueId
                                            )
                                        {
                                            return Err(
                                                WeldsError::Database(
                                                    welds::connections::Error
                                                        ::ColumnNotFound(
                                                            format!(
                                                                "Possible form id {:?} matches not for parent form id #{:?}",
                                                                formId,
                                                                formValueId
                                                            )
                                                        )
                                                        .into()
                                                )
                                            );
                                        }
                                    }
                                }
                            }
                            _ => unimplemented!(),
                        }
                    }

                    fields.push(field);
                }

                form.form_fields = Some(fields);
                repository.molgenDbData.push(form);

                return Ok(());
            }
        }
    }

    Err(WeldsError::RowNowFound)
}
