/// Asynchronously creates and populates form fields for a given form ID, including their values and options,
/// and appends the resulting form data to the provided repository.
///
/// # Arguments
/// * `exportData` - A boolean flag indicating whether to export data or not.
/// * `username` - The username performing the operation.
/// * `processes` - A reference to a vector of database process states.
/// * `expressions` - A reference to a vector of string expressions used to determine query parameters and SQL scripts.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting form data will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
/// * `Ok(())` if the operation is successful and the form data is appended to the repository.
/// * `Err(WeldsError)` if any error occurs during the process, such as missing data or database errors.
///
/// # Details
/// - Parses the provided expressions to extract parameters and SQL scripts.
/// - Fetches process, form, and field data from the database.
/// - For each field, retrieves its options and current value based on its type (e.g., enum, text, boolean, integer, float, date, datetime, form).
/// - Handles nested/child forms if the field type is a form.
/// - If necessary, generates new form value IDs and updates the database accordingly.
/// - Appends the fully populated form (with fields and values) to the provided repository.
///
/// # Errors
/// Returns `WeldsError::RowNowFound` if the required form or process cannot be found.
use crate::InternalData::Scheme::FormValueIdResultData;
use crate::Transformation::Query::GetChildForms;
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        process::DBProcess,
        KindOfFieldType,
        Scheme::{FieldListResultData, FormListByProcessIdResultData, ProcessValueIdResultData},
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
    exportData: bool,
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

        let foundProcessOption = processes.iter().find(|s| s.id.eq(&processId));
        if let Some(foundProcess) = foundProcessOption {
            let formListResult = fetchDataAsync::<FormListByProcessIdResultData>(
                &formlistExpression,
                &[&includeInactives, &foundProcess.id],
                connector,
            )
            .await?;

            let mut generateFormValueIdForFormFields = false;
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
                                if let Some(formValueId) = form.parent_form_value_id.as_ref() {
                                    field.child_forms = GetChildForms(
                                        username,
                                        &formId,
                                        formValueId,
                                        &patientId,
                                        &processValueId,
                                        processes,
                                        includeInactives,
                                        connector,
                                    )
                                    .await?;
                                }

                                if !exportData {
                                    generateFormValueIdForFormFields = formValueId.is_none();
                                }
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
