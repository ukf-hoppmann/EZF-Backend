/// Inserts or updates a form in the database based on the provided expressions and parameters.
///
/// This function performs the following steps:
/// - Retrieves the user by username from the database.
/// - Parses the provided expressions to determine the SQL scripts for insert/update operations.
/// - Decodes and deserializes the form data from a base64-encoded JSON string.
/// - Fetches necessary form value data and IDs.
/// - Inserts or updates form values and related data in the database.
/// - Updates the repository with the persisted form data.
///
/// # Arguments
/// * `username` - The name of the user performing the operation.
/// * `expressions` - A vector of strings containing operation expressions and parameters.
/// * `repository` - A mutable reference to the persistence repository for storing results.
/// * `transaction` - A database transaction client.
///
/// # Returns
/// Returns the number of affected rows on success, or a `WeldsError` on failure.
///
/// # Errors
/// Returns an error if:
/// - The user is not found.
/// - Any insert/update operation fails.
/// - The form data cannot be decoded or deserialized.
/// - One or more field values could not be persisted.
///
/// # Example
/// ```rust
/// let affected_rows = InsertOrUpdateForm(
///     "username",
///     &expressions,
///     &mut repository,
///     transaction,
/// ).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::users::DBUser,
    Transformation::Write::DBImport::ProcessDataset::InsertValues,
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{FormCore::Form, PersistCore::PersistData},
    Repositories::PersistDataRepository::PersistDataRepository,
};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn InsertOrUpdateForm(
    username: &str,
    expressions: &Vec<String>,
    repository: &mut Box<PersistDataRepository>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).unwrap();
    let user =
        fetchDataAsync::<DBUser>(&userExpression, &[&username.to_string()], transaction).await?;

    if user.is_empty() {
        return Err(WeldsError::InsertFailed(format!(
            "- '{}' not found",
            username
        )));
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
    let mut hasErrors = false;
    let paramStr = first.0.trim().to_string();
    let params: Vec<_> = paramStr.split(';').collect();
    if 5 == params.len() {
        let new = params[0].trim().to_lowercase().parse::<bool>().unwrap();
        let ref mut processValueId = params[1].trim().to_lowercase().to_string();
        let ref mut patientId = params[2].trim().to_lowercase().to_string();
        let ref mut processId = params[3].trim().to_lowercase().to_string();
        let encodedJson = general_purpose::STANDARD.decode(&params[4].to_string());
        if let Ok(decodedJson) = encodedJson {
            let json = String::from_utf8(decodedJson).unwrap();
            let formResult = serde_json::from_str::<Form>(&json);
            if let Ok(form) = formResult.as_ref() {
                let ref formId = form.form_id.as_ref().unwrap().clone();
                let formPosition = form.form_position;

                let ref formValueData = crate::Transformation::Write::DBImport::FetchFormValueData(
                    new,
                    loading,
                    affectedRows,
                    formId,
                    formPosition,
                    userId,
                    processId,
                    patientId,
                    processValueId,
                    insertFormValuesExpression,
                    insertProcessValuesExpression,
                    updateProcessValuesExpression,
                    transaction,
                )
                .await?;

                let pivotFieldId = None;
                let parentFormId = None;
                let childformValueId = None;

                let ref formValueId = match form.parent_form_value_id.as_ref() {
                    Some(formValueId) => formValueId.clone(),
                    None => crate::Transformation::Write::DBImport::FetchFormValueId(formValueData),
                };

                InsertValues(
                    loading, // Indicates if value inserting based on loader
                    &mut hasErrors,
                    form,
                    parentFormId,
                    pivotFieldId,
                    userId,
                    patientId,
                    processValueId,
                    formValueId,
                    childformValueId,
                    affectedRows,
                    transaction,
                )
                .await?;

                let persist = Box::new(PersistData {
                    data: Some(Box::new(form.clone())),
                    error: None,
                });
                repository.persistence = Some(persist);
            }
        }
    }

    if hasErrors {
        return Err(WeldsError::InsertFailed(
            "- One or more field values could not be set due persisting data".to_string(),
        ));
    }

    Ok(*affectedRows)
}
