/// Asynchronously creates and populates form fields for a given form ID, using provided query expressions,
/// a mutable repository, and a database connector. This function performs the following steps:
/// - Parses the query expressions to extract SQL scripts for form and field data retrieval.
/// - Extracts parameters (process value ID, process ID, form ID) from the expressions.
/// - If a specific process value ID is provided, fetches related patient and process IDs.
/// - Finds the corresponding process and form in the database.
/// - Retrieves the list of fields for the form, and for each field:
///     - Determines its type and fetches enumeration options if applicable.
///     - If patient and process value IDs are specified, fetches the field's value from the database,
///       handling different field types (enum, string, integer, date, datetime, boolean, float).
/// - Populates the repository with the form and its fields.
/// - Returns the list of processes if successful, or a `RowNowFound` error if no matching form is found.
///
/// # Arguments
/// * `expressions` - A vector of query expression strings used to determine SQL scripts and parameters.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` for storing the resulting form data.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
/// * `Ok(Vec<DbState<DBProcess>>)` - The list of processes if the form and fields are successfully created.
/// * `Err(WeldsError)` - If no matching form is found or a database error occurs.
///
/// # Errors
/// Returns `WeldsError::RowNowFound` if the form or process cannot be found, or propagates any database errors encountered.
///
/// # Example
/// ```rust
/// let result = CreateFormFieldsByFormId(&expressions, &mut repository, connector).await?;
/// ```
use crate::{
    DataAccess::{ProcessReader::ProcessReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{
        process::DBProcess,
        KindOfFieldType,
        Scheme::{FieldListResultData, FormListResultData, ProcessValueIdResultData},
    },
};
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{FieldCore::Field, FormCore::Form},
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

pub(crate) async fn CreateFormFieldsByFormId(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let processes = readProcessTable(connector).await?;

    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    let mut formlistExpression = String::default();
    let mut fieldlistExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<QueryType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                QueryType::QueryFormListResultData => {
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
    if 3 == params.len() {
        let mut patientId = "*".to_string();
        let processValueId = params[0].trim().to_lowercase().to_string();
        let mut processId = params[1].trim().to_lowercase().to_string();
        let formId = params[2].trim().to_lowercase().to_string();

        if processValueId != "*" {
            let expression =
                GetQueryExpression(&QueryType::QueryProcessValueIdResultData.to_string()).unwrap();
            let processValues = fetchDataAsync::<ProcessValueIdResultData>(
                &expression,
                &[&processValueId],
                connector,
            )
            .await?;

            if !processValues.is_empty() {
                let processValue = processValues.first().unwrap();
                patientId = processValue.patientId.clone();
                processId = processValue.processId.clone();
            }
        }

        let foundProcessOption = processes.iter().enumerate().find(|s| *s.1.id == processId);
        if let Some(foundProcess) = foundProcessOption {
            let formListResult = fetchDataAsync::<FormListResultData>(
                &formlistExpression,
                &[&foundProcess.1.id],
                connector,
            )
            .await?;

            let foundFormOption = formListResult
                .iter()
                .enumerate()
                .find(|s| *s.1.form_id == formId);
            if let Some(foundForm) = foundFormOption {
                let mut form = Box::new(Form::default());
                form.form_id = Some(foundForm.1.form_id.clone());
                form.form_name = foundForm.1.form_name.clone();
                form.form_label = Some(foundForm.1.form_label.clone());
                form.form_position = foundForm.1.form_position;
                form.active = Some(foundForm.1.active);
                let mut fields = Vec::default();
                let fieldListResult = fetchDataAsync::<FieldListResultData>(
                    &fieldlistExpression,
                    &[&formId],
                    connector,
                )
                .await?;

                for fieldResult in fieldListResult.iter() {
                    let mut field = Field::default();
                    field.field_id = Some(fieldResult.id.clone());
                    field.field_name = fieldResult.field_name.clone();
                    field.field_label = Some(fieldResult.field_label.clone());
                    field.field_type = fieldResult.field_type.clone();
                    field.field_order = Some(fieldResult.field_order);
                    field.active = Some(fieldResult.active);
                    field.field_mandatory = Some(fieldResult.field_manatory);
                    let fieldEnumTypeResult =
                        field.field_type.to_uppercase().parse::<KindOfFieldType>();
                    let fieldEnumType = fieldEnumTypeResult.unwrap();

                    // get options for enumerations
                    let fieldId = field.field_id.as_ref().unwrap();
                    if KindOfFieldType::ENUM == fieldEnumType {
                        field.enum_values = super::Entities::EnumOptions::GetEnumOptions(
                            fieldId, &formId, connector,
                        )
                        .await?;
                    }

                    // get values from database
                    if (patientId != "*") && !processValueId.is_empty() {
                        match fieldEnumType {
                            KindOfFieldType::ENUM => {
                                field.field_value = super::Entities::EnumValue::GetEnumValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    connector,
                                )
                                .await?;
                            }
                            KindOfFieldType::STR => {
                                field.field_value = super::Entities::TextValue::GetTextValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    connector,
                                )
                                .await?;
                            }
                            KindOfFieldType::INTEGER => {
                                field.field_value = super::Entities::NumberValue::GetIntValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    connector,
                                )
                                .await?;
                            }
                            KindOfFieldType::DATE => {
                                field.field_value = super::Entities::DatetimeValue::GetDateValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    connector,
                                )
                                .await?;
                            }
                            KindOfFieldType::DATETIME => {
                                field.field_value =
                                    super::Entities::DatetimeValue::GetDatetimeValue(
                                        fieldId,
                                        &patientId,
                                        &processValueId,
                                        &formId,
                                        connector,
                                    )
                                    .await?;
                            }
                            KindOfFieldType::BOOL => {
                                field.field_value = super::Entities::BooleanValue::GetBoolValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    connector,
                                )
                                .await?;
                            }
                            KindOfFieldType::FLOAT => {
                                field.field_value = super::Entities::NumberValue::GetFloatValue(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    connector,
                                )
                                .await?;
                            }
                            _ => unreachable!(),
                        }
                    }

                    fields.push(field);
                }

                form.form_fields = Some(fields);
                repository.molgenDbData.push(form);

                return Ok(processes);
            }
        }
    }

    Err(WeldsError::RowNowFound)
}
