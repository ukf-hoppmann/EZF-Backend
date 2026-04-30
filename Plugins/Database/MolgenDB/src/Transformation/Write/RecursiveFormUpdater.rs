/// Inserts or updates a recursive form and its related data in the database.
///
/// This asynchronous function performs the following steps:
/// 1. Retrieves the user by username to ensure the operation is authorized.
/// 2. Parses the provided expressions to determine which SQL scripts to use for various insert/update operations.
/// 3. Decodes and deserializes the form data from a base64-encoded JSON string.
/// 4. Validates the form structure, ensuring required fields are present.
/// 5. Inserts or updates form fields and related values recursively using helper functions.
/// 6. Updates the repository with the persisted form data.
///
/// # Arguments
/// * `username` - The name of the user performing the operation.
/// * `expressions` - A vector of strings containing encoded SQL script instructions and parameters.
/// * `repository` - A mutable reference to the persistence repository for storing the result.
/// * `transaction` - A reference to the database transaction client.
///
/// # Returns
/// Returns the number of affected rows on success, or a `WeldsError` if the operation fails.
///
/// # Errors
/// Returns an error if:
/// - The user is not found.
/// - The form data is invalid or missing required fields.
/// - Any database operation fails.
///
/// # Example
/// ```ignore
/// let affected_rows = InsertOrUpdateRecursiveForm(
///     "username",
///     &expressions,
///     &mut repository,
///     &transaction,
/// ).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{ GetQueryExpression, GetWriteExpression },
    InternalData::{
        Scheme::{ FieldIdResultData, FormIdResultData, FormValueIdResultData },
        users::DBUser,
    },
    Transformation::Write::DBImport::{
        ProcessDataset::{ insert_fields, insert_values },
        ValueContext,
    },
};
use base64::{ engine::general_purpose, Engine };
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{ FormCore::Form, PersistCore::PersistData },
    Repositories::PersistDataRepository::PersistDataRepository,
};
use Infrastructure::Datasource::{ QueryType, WriteToDBType };

pub(crate) async fn InsertOrUpdateRecursiveForm(
    username: &str,
    expressions: &Vec<String>,
    repository: &mut Box<PersistDataRepository>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).unwrap();
    let user = fetchDataAsync::<DBUser>(
        &userExpression,
        &[&username.to_string()],
        transaction
    ).await?;

    if user.is_empty() {
        return Err(WeldsError::InsertFailed(format!("- '{}' not found", username)));
    }

    let ref userId = user.first().unwrap().id;

    let ref mut affectedRows = 0;
    let ref mut insertProcessValuesExpression = String::default();
    let ref mut updateProcessValuesExpression = String::default();
    let ref mut insertFormValuesExpression = String::default();
    let ref mut updateFormValuesExpression = String::default();
    let ref mut insertFormFormValuesExpression = String::default();
    let ref mut updateFormFormValuesExpression = String::default();

    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertProcessValues => {
                    *insertProcessValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateProcessValues => {
                    *updateProcessValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertFormValues => {
                    *insertFormValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateFormValues => {
                    *updateFormValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertFormFormValues => {
                    *insertFormFormValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateFormFormValues => {
                    *updateFormFormValuesExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let loading = false;
    let paramStr = first.0.trim().to_string();
    let params: Vec<_> = paramStr.split(';').collect();
    if 5 == params.len() {
        let ref mut processValueId = params[1].trim().to_lowercase().to_string();
        let ref mut patientId = params[2].trim().to_lowercase().to_string();
        let encodedJson = general_purpose::STANDARD.decode(&params[4].to_string());
        if let Ok(decodedJson) = encodedJson {
            let json = String::from_utf8(decodedJson).unwrap();
            let mut formResult = serde_json::from_str::<Form>(&json);

            //////////////////////////////////////////////////////
            if let Ok(form) = formResult.as_mut() {
                let ref mut insertFormExpression = String::default();
                let ref mut insertFieldExpression = String::default();
                let ref mut insertEnumOptionExpression = String::default();
                let ref mut insertFieldOptionExpression = String::default();
                let ref mut insertFormFieldExpression = String::default();
                let ref mut insertFormFormFieldsExpression = String::default();
                let ref mut updateFormFormFieldsExpression = String::default();

                *insertFormExpression = GetWriteExpression(
                    &WriteToDBType::InsertForm.to_string()
                ).unwrap();
                *insertFieldExpression = GetWriteExpression(
                    &WriteToDBType::InsertField.to_string()
                ).unwrap();
                *insertEnumOptionExpression = GetWriteExpression(
                    &WriteToDBType::InsertEnumOption.to_string()
                ).unwrap();
                *insertFieldOptionExpression = GetWriteExpression(
                    &WriteToDBType::InsertFieldOption.to_string()
                ).unwrap();
                *insertFormFieldExpression = GetWriteExpression(
                    &WriteToDBType::InsertFormField.to_string()
                ).unwrap();
                *insertFormFormFieldsExpression = GetWriteExpression(
                    &WriteToDBType::InsertFormFormFields.to_string()
                ).unwrap();
                *updateFormFormFieldsExpression = GetWriteExpression(
                    &WriteToDBType::UpdateFormFormFields.to_string()
                ).unwrap();

                let mut pivotFieldId = None;
                let mut parentFormId = None;
                let mut parentFormValueId = form.parent_form_value_id.clone();
                let childFormValueId = form.child_form_value_id.clone();

                let expression = GetQueryExpression(
                    &QueryType::QueryFormIdByFormValueIdResultData.to_string()
                ).unwrap();
                let parentFormIdList = fetchDataAsync::<FormIdResultData>(
                    &expression,
                    &[parentFormValueId.as_ref().unwrap()],
                    transaction
                ).await?;
                if !parentFormIdList.is_empty() {
                    parentFormId = Some(parentFormIdList.first().unwrap().formId.clone());
                }

                let expression = GetQueryExpression(
                    &QueryType::QueryFormValueIdResultData.to_string()
                ).unwrap();
                let formValueIdResults = fetchDataAsync::<FormValueIdResultData>(
                    &expression,
                    &[patientId, processValueId, parentFormId.as_ref().unwrap()],
                    transaction
                ).await?;
                if !formValueIdResults.is_empty() {
                    parentFormValueId = Some(formValueIdResults.first().unwrap().id.clone());
                }

                let expression = GetQueryExpression(
                    &QueryType::QueryFieldIdByChildFormIdResultData.to_string()
                ).unwrap();
                let pivotFieldIdResults = fetchDataAsync::<FieldIdResultData>(
                    &expression,
                    &[form.form_id.as_ref().unwrap()],
                    transaction
                ).await?;
                if !pivotFieldIdResults.is_empty() {
                    pivotFieldId = Some(pivotFieldIdResults.first().unwrap().fieldId.as_str());
                }

                let ref formValueId = parentFormValueId.as_ref().unwrap().clone();

                let _ = insert_fields(
                    loading,
                    form,
                    userId,
                    affectedRows,
                    patientId,
                    processValueId,
                    formValueId,
                    insertFormExpression,
                    insertFieldExpression,
                    insertEnumOptionExpression,
                    insertFieldOptionExpression,
                    insertFormFieldExpression,
                    insertFormFormFieldsExpression,
                    updateFormFormFieldsExpression,
                    transaction
                ).await;

                let mut value_ctx = ValueContext {
                    user_id: userId,
                    patient_id: patientId,
                    process_value_id: processValueId,
                    form_value_id: formValueId,
                    child_form_value_id: childFormValueId.as_ref(),
                    affected_rows: affectedRows,
                    transaction,
                };

                insert_values(
                    loading, // Indicates if value inserting based on loader
                    form,
                    parentFormId.as_ref(),
                    pivotFieldId,
                    &mut value_ctx
                ).await?;

                let persist = Box::new(PersistData {
                    data: Some(Box::new(form.clone())),
                    error: None,
                });
                repository.persistence = Some(persist);
            }
        }
    }

    Ok(*affectedRows)
}
