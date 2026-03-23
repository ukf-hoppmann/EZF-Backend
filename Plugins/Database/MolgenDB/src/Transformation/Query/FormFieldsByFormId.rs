/// Asynchronously creates and populates form fields for a given form ID, based on provided process and expression data.
///
/// This function performs the following steps:
/// 1. Parses the input expressions to extract SQL script identifiers and parameters.
/// 2. Determines whether inactive records should be included.
/// 3. Retrieves process, form, and field data from the database using the provided connector.
/// 4. For each field, fetches additional options and values depending on the field type (e.g., enumeration options, text values, boolean values, etc.).
/// 5. Populates a `Form` object with its associated fields and pushes it into the repository.
///
/// # Arguments
/// * `processes` - A vector of database process states to search for the relevant process.
/// * `expressions` - A vector of strings containing encoded query and parameter information.
/// * `repository` - A mutable reference to the core data repository where the resulting form will be stored.
/// * `connector` - A database client used to execute queries.
///
/// # Returns
/// * `Ok(())` if the form fields were successfully created and stored in the repository.
/// * `Err(WeldsError)` if any step fails, such as missing data or database errors.
///
/// # Errors
/// Returns `WeldsError::RowNowFound` if the required process or form cannot be found.
///
/// # Example
/// ```ignore
/// let result = CreateFormFieldsByFormId(&processes, &expressions, &mut repository, connector).await;
/// ```
use crate::InternalData::Scheme::FormValueIdResultData;
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        process::DBProcess,
        KindOfFieldType,
        Scheme::{FieldListResultData, FormListResultData, ProcessValueIdResultData},
    },
};
use base64::engine::general_purpose;
use base64::Engine;
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::Interfaces::IData::IData;
use Entities::Repositories::PersistDataRepository::PersistDataRepository;
use Entities::{
    Data::{FieldCore::Field, FormCore::Form},
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn CreateFormFieldsByFormId(
    username: &str,
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let parameter = first.1.split_once(':');
    let sqlScripts: Vec<_> = parameter.as_ref().unwrap().1.split(':').collect();
    let includeInactives = parameter
        .as_ref()
        .unwrap()
        .0
        .contains(true.to_string().as_str());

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
        let mut formValueId = None;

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

                let expression =
                    GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string()).unwrap();
                let formValueIdResults = fetchDataAsync::<FormValueIdResultData>(
                    &expression,
                    &[&patientId, &processValueId, &formId],
                    connector,
                )
                .await?;
                if !formValueIdResults.is_empty() {
                    formValueId = Some(formValueIdResults.first().unwrap().id.clone());
                }
            }
        }

        let foundProcessOption = processes.iter().enumerate().find(|s| *s.1.id == processId);
        if let Some(foundProcess) = foundProcessOption {
            let formListResult = fetchDataAsync::<FormListResultData>(
                &formlistExpression,
                &[&includeInactives, &foundProcess.1.id],
                connector,
            )
            .await?;

            let mut generateFormValueIdForFormFields = false;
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
                    &[&includeInactives, &formId],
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
                    field.field_mandatory = Some(fieldResult.field_mandatory);
                    let fieldTypeResult =
                        field.field_type.to_uppercase().parse::<KindOfFieldType>();
                    let fieldType = fieldTypeResult.unwrap();

                    // get options for enumerations
                    let fieldId = field.field_id.as_ref().unwrap();
                    if KindOfFieldType::ENUM == fieldType {
                        field.enum_options = super::Entities::EnumOptions::GetEnumOptions(
                            fieldId,
                            &formId,
                            includeInactives,
                            connector,
                        )
                        .await?;
                    } else if KindOfFieldType::FORM == fieldType {
                        field.field_options = super::Entities::FieldOptions::GetFieldOptions(
                            fieldId,
                            &formId,
                            includeInactives,
                            connector,
                        )
                        .await?;
                    }

                    // get values from database
                    if (patientId != "*") && !processValueId.is_empty() {
                        match fieldType {
                            KindOfFieldType::ENUM => {
                                field.field_value = super::Entities::EnumValue::GetEnumValueAsId(
                                    fieldId,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &mut formValueId,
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
                                    &mut formValueId,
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
                                    &mut formValueId,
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
                                    &mut formValueId,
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
                                    &mut formValueId,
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
                                    &mut formValueId,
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
                                        &mut formValueId,
                                        connector,
                                    )
                                    .await?;
                            }
                            KindOfFieldType::FORM => {
                                field.field_value =
                                    super::Entities::FieldOptionValue::GetFieldOptionAsId(
                                        fieldId, connector,
                                    )
                                    .await?;

                                form.parent_form_value_id = formValueId.clone();
                                // form.child_form_value_id =
                                //     crate::Transformation::Query::GetChildFormValueIdFromOptions(
                                //         &field
                                //             .field_options
                                //             .as_ref()
                                //             .unwrap()
                                //             .iter()
                                //             .find(|o| {
                                //                 o.id.as_ref().unwrap()
                                //                     == field.field_value.as_str().unwrap()
                                //             })
                                //             .map(|o| o.option.clone())
                                //             .unwrap_or_default(),
                                //     );

                                field
                                    .field_options
                                    .as_mut()
                                    .unwrap()
                                    .iter_mut()
                                    .for_each(|o| {
                                        o.option =
                                            crate::Transformation::Query::GetFormIdFromOptions(
                                                &o.option,
                                            )
                                            .unwrap_or_default();
                                    });

                                generateFormValueIdForFormFields = formValueId.is_none();
                            }
                            _ => unimplemented!(),
                        }
                    }

                    fields.push(field);
                }

                if generateFormValueIdForFormFields {
                    let params = format!(
                        "{};{};{};{};{}:{}:{}:{}:{}:{}:{}",
                        true.to_string(), // it's the new flag
                        processValueId,
                        patientId,
                        processId,
                        general_purpose::STANDARD.encode(form.to_json().unwrap()),
                        WriteToDBType::InsertProcessValues.to_string(),
                        WriteToDBType::UpdateProcessValues.to_string(),
                        WriteToDBType::InsertFormValues.to_string(),
                        WriteToDBType::UpdateFormValues.to_string(),
                        WriteToDBType::InsertFormFormValues.to_string(),
                        WriteToDBType::UpdateFormFormValues.to_string(),
                    );

                    let ref expressions = vec![params];

                    let mut repo = Box::new(PersistDataRepository::default());
                    let _ = crate::Transformation::Write::FormUpdater::InsertOrUpdateForm(
                        &username,
                        expressions,
                        &mut repo,
                        connector,
                    )
                    .await?;

                    let expression =
                        GetQueryExpression(&QueryType::QueryProcessValueIdResultData.to_string())
                            .unwrap();
                    let processValues = fetchDataAsync::<ProcessValueIdResultData>(
                        &expression,
                        &[&processValueId],
                        connector,
                    )
                    .await?;

                    if !processValues.is_empty() {
                        let expression =
                            GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string())
                                .unwrap();
                        let formValueIdResults = fetchDataAsync::<FormValueIdResultData>(
                            &expression,
                            &[&patientId, &processValueId, &formId],
                            connector,
                        )
                        .await?;
                        if !formValueIdResults.is_empty() {
                            form.parent_form_value_id =
                                Some(formValueIdResults.first().unwrap().id.clone());
                        }
                    }
                }

                form.form_fields = Some(fields);
                repository.molgenDbData.push(form);

                return Ok(());
            }
        }
    }

    Err(WeldsError::RowNowFound)
}
