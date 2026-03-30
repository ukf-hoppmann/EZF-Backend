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
        process::DBProcess,
        KindOfFieldType,
        Scheme::{
            ChildFormValueResultData, FieldListResultData, FormListByFormIdResultData,
            FormListByProcessIdResultData, ProcessValueIdResultData,
        },
    },
    Transformation::Query::GetChildFormsRecursivly,
};
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{FieldCore::Field, FormCore::Form},
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

pub(crate) async fn CreateRecursiveFormFieldsByFormId(
    username: &str,
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();

    let mut parameter = first.1.split_once(':');
    let parentFormValueId = parameter.as_ref().unwrap().0.trim().to_lowercase();

    parameter = parameter.as_ref().unwrap().1.split_once(':');
    let childFormValueId = parameter.as_ref().unwrap().0.trim().to_lowercase();

    parameter = parameter.as_ref().unwrap().1.split_once(':');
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
        let mut newChildFormValueId = childFormValueId.clone();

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

            if "*" == newChildFormValueId {
                let expression =
                    GetQueryExpression(&QueryType::QueryChildFormValueResultData.to_string())
                        .unwrap();
                let formFormValueResults = fetchDataAsync::<ChildFormValueResultData>(
                    &expression,
                    &[&formId, &patientId, &processValueId, &parentFormValueId],
                    connector,
                )
                .await?;

                if !formFormValueResults.is_empty() {
                    let foundFormFormValueResult = formFormValueResults
                        .into_iter()
                        .find(|f| f.formValueId.eq(&parentFormValueId.to_lowercase()));
                    if let Some(formValueResult) = foundFormFormValueResult.as_ref() {
                        newChildFormValueId = formValueResult.childFormValueId.clone();
                    }
                }
            }
        }

        if "*" == newChildFormValueId {
            newChildFormValueId = uuid::Uuid::new_v4().to_string();
        }

        let foundProcessOption = processes.into_iter().find(|s| s.id.eq(&processId));
        if let Some(foundProcess) = foundProcessOption {
            let formListResult = fetchDataAsync::<FormListByProcessIdResultData>(
                &formlistExpression,
                &[&includeInactives, &foundProcess.id],
                connector,
            )
            .await?;

            let foundFormOption = match formListResult.iter().find(|s| s.form_id.eq(&formId)) {
                Some(form) => Some(FormListByProcessIdResultData {
                    id: form.id.clone(),
                    form_id: form.form_id.clone(),
                    form_name: form.form_name.clone(),
                    form_label: form.form_label.clone(),
                    form_position: form.form_position,
                    active: form.active,
                }),
                None => {
                    let expression =
                        GetQueryExpression(&QueryType::QueryFormListByFormIdResultData.to_string())
                            .unwrap();
                    let formIdResults = fetchDataAsync::<FormListByFormIdResultData>(
                        &expression,
                        &[&includeInactives, &formId],
                        connector,
                    )
                    .await?;

                    let foundForm = match formIdResults.iter().find(|s| s.id.eq(&formId)) {
                        Some(form) => Some(FormListByProcessIdResultData {
                            id: String::default(),
                            form_id: form.id.clone(),
                            form_name: form.form_name.clone(),
                            form_label: form.form_label.clone(),
                            form_position: 0,
                            active: form.active,
                        }),
                        None => None,
                    };
                    foundForm
                }
            };

            if let Some(formResultData) = foundFormOption.as_ref() {
                let mut form = Box::new(Form::default());
                form.form_id = Some(formResultData.form_id.clone());
                form.form_name = formResultData.form_name.clone();
                form.form_label = Some(formResultData.form_label.clone());
                form.form_position = formResultData.form_position;
                form.parent_form_value_id = Some(parentFormValueId.clone());
                form.child_form_value_id = Some(newChildFormValueId.clone());
                form.active = Some(formResultData.active);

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
                    let mut readFormValueId = Some(newChildFormValueId.clone());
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
                                    &mut readFormValueId,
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
                                    &mut readFormValueId,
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
                                    &mut readFormValueId,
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
                                    &mut readFormValueId,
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
                                    &mut readFormValueId,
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
                                    &mut readFormValueId,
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
                                        &mut readFormValueId,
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

                                let formValueId = readFormValueId;
                                if let Some(formValueId) = formValueId.as_ref() {
                                    field.child_forms = Box::pin(GetChildFormsRecursivly(
                                        username,
                                        &formId,
                                        formValueId,
                                        &patientId,
                                        &processValueId,
                                        processes,
                                        includeInactives,
                                        connector,
                                    ))
                                    .await?;

                                    if let Some(childs) = field.child_forms.as_ref() {
                                        let parentForm = Some(form.as_ref());
                                        if crate::Transformation::Query::HasErrors(
                                            parentForm,
                                            childs,
                                            formValueId,
                                        ) {
                                            return Err(WeldsError::Database(
                                                welds::connections::Error::ColumnNotFound(format!(
                                                    "Possible form id {:?} matches not for parent form value id #{:?} and/or child form value id #{:?}",
                                                    formId,
                                                    parentFormValueId,
                                                    childFormValueId,
                                                ))
                                                .into(),
                                            ));
                                        }
                                    }
                                }
                            }
                            _ => unimplemented!(),
                        }
                    }

                    fields.push(field);
                }

                // let params = format!(
                //     "{};{};{};{};{}:{}:{}:{}:{}:{}:{}",
                //     true.to_string(), // it's the new flag
                //     processValueId,
                //     patientId,
                //     processId,
                //     general_purpose::STANDARD.encode(form.to_json().unwrap()),
                //     WriteToDBType::InsertProcessValues.to_string(),
                //     WriteToDBType::UpdateProcessValues.to_string(),
                //     WriteToDBType::InsertFormValues.to_string(),
                //     WriteToDBType::UpdateFormValues.to_string(),
                //     WriteToDBType::InsertFormFormValues.to_string(),
                //     WriteToDBType::UpdateFormFormValues.to_string(),
                // );

                // let ref expressions = vec![params];

                // let mut repo = Box::new(PersistDataRepository::default());
                // let _ = crate::Transformation::Write::RecursiveFormUpdater::InsertOrUpdateRecursiveForm(
                //     &username,
                //     expressions,
                //     &mut repo,
                //     connector,
                // )
                // .await?;

                // let expression =
                //     GetQueryExpression(&QueryType::QueryProcessValueIdResultData.to_string())
                //         .unwrap();
                // let processValues = fetchDataAsync::<ProcessValueIdResultData>(
                //     &expression,
                //     &[&processValueId],
                //     connector,
                // )
                // .await?;

                // if !processValues.is_empty() {
                //     let expression =
                //         GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string())
                //             .unwrap();
                //     let formValueIdResults = fetchDataAsync::<FormValueIdResultData>(
                //         &expression,
                //         &[&patientId, &processValueId, &formId],
                //         connector,
                //     )
                //     .await?;
                //     if !formValueIdResults.is_empty() {
                //         form.parent_form_value_id =
                //             Some(formValueIdResults.first().unwrap().id.clone());
                //     }
                // }

                form.form_fields = Some(fields);
                repository.molgenDbData.push(form);

                return Ok(());
            }
        }
    }

    Err(WeldsError::RowNowFound)
}
