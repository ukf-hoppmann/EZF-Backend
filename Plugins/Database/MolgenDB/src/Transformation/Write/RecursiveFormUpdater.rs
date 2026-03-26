/// Inserts or updates a recursive form in the database for a given user.
///
/// This function performs the following steps:
/// - Retrieves the user by username from the database.
/// - Parses the provided expressions to determine the SQL scripts for insert/update operations.
/// - Decodes and deserializes the form data from a base64-encoded JSON string.
/// - Inserts form values into the database using the appropriate SQL expressions.
/// - Updates the repository with the persisted form data.
/// - Returns the number of affected rows or an error if the operation fails.
///
/// # Arguments
/// * `username` - The name of the user for whom the operation is performed.
/// * `expressions` - A vector of strings containing the expressions to determine SQL scripts.
/// * `repository` - A mutable reference to the persistence data repository.
/// * `transaction` - A reference to the database transaction client.
///
/// # Returns
/// * `Ok(u64)` - The number of affected rows if the operation succeeds.
/// * `Err(WeldsError)` - An error if the user is not found or if persisting data fails.
///
/// # Errors
/// Returns `WeldsError::InsertFailed` if the user is not found or if one or more field values could not be set due to persisting data.
///
/// # Example
/// ```rust
/// let affected_rows = InsertOrUpdateRecursiveForm(
///     "username",
///     &expressions,
///     &mut repository,
///     transaction,
/// ).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{
        users::DBUser,
        Scheme::{ChildFormValueResultData, FormIdByFormValueIdResultData},
    },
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

pub(crate) async fn InsertOrUpdateRecursiveForm(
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
        let ref mut processValueId = params[1].trim().to_lowercase().to_string();
        let ref mut patientId = params[2].trim().to_lowercase().to_string();
        let encodedJson = general_purpose::STANDARD.decode(&params[4].to_string());
        if let Ok(decodedJson) = encodedJson {
            let json = String::from_utf8(decodedJson).unwrap();
            let formResult = serde_json::from_str::<Form>(&json);
            if let Ok(form) = formResult.as_ref() {
                let formId = form.form_id.as_ref().unwrap();
                let formValueId = form.parent_form_value_id.as_ref().unwrap();
                let childFormValueId = Some(form.child_form_value_id.as_ref().unwrap());

                let expression =
                    GetQueryExpression(&QueryType::QueryChildFormValueResultData.to_string())
                        .unwrap();
                let formFormValueResults = fetchDataAsync::<ChildFormValueResultData>(
                    &expression,
                    &[formId, patientId, processValueId, formValueId],
                    transaction,
                )
                .await?;

                // TODO GKO here we assume that there is only one pivot field per form value, which is currently the case in the application. If there could be multiple pivot fields in the future, this logic would need to be adjusted to handle that scenario.
                let pivotFieldId = match formFormValueResults.first() {
                    Some(result) => Some(result.fieldId.clone()),
                    None => None,
                };

                let expression =
                    GetQueryExpression(&QueryType::QueryFormIdByFormValueIdResultData.to_string())
                        .unwrap();
                let formIdResultData = fetchDataAsync::<FormIdByFormValueIdResultData>(
                    &expression,
                    &[formValueId],
                    transaction,
                )
                .await?;

                let parentFormId = match formIdResultData.first() {
                    Some(result) => Some(result.formId.clone()),
                    None => None,
                };

                InsertValues(
                    loading, // Indicates if value inserting based on loader
                    &mut hasErrors,
                    form,
                    parentFormId.as_ref(),
                    pivotFieldId.as_ref(),
                    userId,
                    patientId,
                    processValueId,
                    formValueId,
                    childFormValueId,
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
