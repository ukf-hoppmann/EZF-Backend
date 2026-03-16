/// Recursively creates and populates form fields for a given form ID, including fetching related data from the database.
///
/// This function parses the provided `expressions` to extract parameters such as parent and child form value IDs,
/// SQL script expressions, and the `includeInactives` flag. It then retrieves process, form, and field data from the
/// database using the provided `connector`, and populates the `repository` with the constructed form and its fields.
/// For each field, it fetches additional options and values depending on the field type (e.g., enumeration options,
/// text values, boolean values, etc.).
///
/// # Arguments
///
/// * `processes` - A reference to a vector of database process states.
/// * `expressions` - A reference to a vector of strings containing query expressions and parameters.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting form data will be stored.
/// * `connector` - A reference to a database client used for executing queries.
///
/// # Returns
///
/// Returns `Ok(())` if the form and its fields were successfully created and added to the repository,
/// or a `WeldsError` if any step fails (e.g., if a required row is not found).
///
/// # Errors
///
/// Returns an error if:
/// - The required parameters cannot be parsed from `expressions`.
/// - Database queries fail or return no results where results are expected.
/// - An unsupported `QueryType` is encountered.
///
/// # Example
///
/// ```ignore
/// let result = CreateRecursiveFormFieldsByFormId(&processes, &expressions, &mut repository, connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        process::DBProcess,
        KindOfFieldType,
        Scheme::{
            ChildFormValueResultData, FieldListResultData, FormListResultData,
            ProcessValueIdResultData,
        },
    },
};
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{FieldCore::Field, FormCore::Form},
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

pub(crate) async fn CreateRecursiveFormFieldsByFormId(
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
    let mut childFormValueId = parameter.as_ref().unwrap().0.trim().to_lowercase();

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
        let mut formValueId = Some(parentFormValueId.clone());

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

            let expression =
                GetQueryExpression(&QueryType::QueryChildFormValueResultData.to_string()).unwrap();
            let formFormValueResults = fetchDataAsync::<ChildFormValueResultData>(
                &expression,
                &[&formId, &patientId, &processValueId, &parentFormValueId],
                connector,
            )
            .await?;
            if !formFormValueResults.is_empty() {
                let foundFormFormValueResult = formFormValueResults
                    .into_iter()
                    .find(|f| f.formValueId.eq(&parentFormValueId));
                if let Some(formValueResult) = foundFormFormValueResult.as_ref() {
                    childFormValueId = formValueResult.childFormValueId.clone();
                    formValueId = Some(childFormValueId.clone());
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
                form.parent_form_value_id = Some(parentFormValueId.clone());
                form.active = Some(foundForm.1.active);

                if childFormValueId == "*" {
                    childFormValueId = uuid::Uuid::new_v4().to_string();
                    form.child_form_value_id = Some(childFormValueId.clone());
                } else {
                    form.child_form_value_id = Some(childFormValueId.clone());
                }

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
                            KindOfFieldType::FORM => {}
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
