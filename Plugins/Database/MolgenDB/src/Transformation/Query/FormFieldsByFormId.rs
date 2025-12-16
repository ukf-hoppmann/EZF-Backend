/// Asynchronously creates and populates form fields for a given form ID, using provided process and expression data.
///
/// This function performs the following steps:
/// 1. Parses the first expression to extract SQL script identifiers and parameters.
/// 2. Determines the appropriate SQL scripts for fetching form and field data.
/// 3. Extracts process value, process ID, and form ID from the parameters.
/// 4. If a specific process value ID is provided, fetches the corresponding patient and process IDs.
/// 5. Searches for the matching process in the provided list of processes.
/// 6. Fetches the form data for the specified process and form ID.
/// 7. If the form is found, fetches the associated field data.
/// 8. For each field:
///     - Populates core field properties.
///     - If the field is an enumeration, fetches its possible options.
///     - If patient and process value IDs are specified, fetches the field's value from the database based on its type.
/// 9. Adds the populated form (with its fields) to the repository.
///
/// # Arguments
/// * `processes` - A reference to a vector of database process states.
/// * `expressions` - A reference to a vector of string expressions used to determine SQL scripts and parameters.
/// * `repository` - A mutable reference to a boxed core data repository where the resulting form data will be stored.
/// * `connector` - A reference to a database client used for executing queries.
///
/// # Returns
/// * `Ok(())` if the operation is successful and the form fields are created and stored in the repository.
/// * `Err(WeldsError)` if any step fails, such as missing data or database errors.
///
/// # Errors
/// Returns `WeldsError::RowNowFound` if the specified process or form cannot be found.
///
/// # Panics
/// Panics if an unsupported query type is encountered or if an unreachable field type is matched.
///
/// # Example
/// ```ignore
/// let result = CreateFormFieldsByFormId(&processes, &expressions, &mut repository, connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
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
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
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
                        field.enum_options = super::Entities::EnumOptions::GetEnumOptions(
                            fieldId, &formId, connector,
                        )
                        .await?;
                        if field.enum_options.is_some() {
                            // GKO for compatbility fill enum_values as well
                            field.enum_values = Some(
                                field
                                    .enum_options
                                    .as_ref()
                                    .unwrap()
                                    .iter()
                                    .enumerate()
                                    .map(|s| s.1.option.clone())
                                    .collect::<Vec<String>>(),
                            );
                        }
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

                return Ok(());
            }
        }
    }

    Err(WeldsError::RowNowFound)
}
