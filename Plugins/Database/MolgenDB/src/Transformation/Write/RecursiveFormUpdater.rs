/// Inserts or updates a recursive form in the database.
///
/// This asynchronous function performs the following steps:
/// 1. Retrieves the user by username from the database.
/// 2. Parses the provided expressions to determine the appropriate SQL write expressions for various operations.
/// 3. Decodes and deserializes the form data from a base64-encoded JSON string.
/// 4. Inserts form values into the database using the provided SQL expressions.
/// 5. Recursively creates form fields by form ID and updates the repository with the persisted data.
///
/// # Arguments
/// * `username` - The name of the user performing the operation.
/// * `expressions` - A vector of strings containing encoded parameters and SQL script identifiers.
/// * `repository` - A mutable reference to a boxed `PersistDataRepository` where the result will be stored.
/// * `transaction` - A reference to the database transaction client.
///
/// # Returns
/// Returns a `Result` containing the number of affected rows on success, or a `WeldsError` on failure.
///
/// # Errors
/// Returns an error if:
/// - The user is not found in the database.
/// - There are issues decoding or deserializing the form data.
/// - Any of the database insert or update operations fail.
/// - One or more field values could not be set due to persisting data.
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
    DataAccess::{
        ProcessReader::ProcessReader::readProcessTable,
        SqlScripts::{GetQueryExpression, GetWriteExpression},
    },
    InternalData::users::DBUser,
    Transformation::{
        Query::RecursiveFormFieldsByFormId::CreateRecursiveFormFieldsByFormId,
        Write::DBImport::ProcessDataset::InsertValues,
    },
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{FormCore::Form, PersistCore::PersistData},
    Interfaces::IDataRepository::IDataRepository,
    Repositories::{
        CoreDataRepository::CoreDataRepository, PersistDataRepository::PersistDataRepository,
    },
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
                let formValueId = form.parent_form_value_id.as_ref().unwrap();
                let childFormValueId = Some(form.child_form_value_id.as_ref().unwrap());

                InsertValues(
                    loading, // Indicates if value inserting based on loader
                    &mut hasErrors,
                    form,
                    userId,
                    patientId,
                    processValueId,
                    formValueId,
                    childFormValueId,
                    insertFormFormValuesExpression,
                    affectedRows,
                    transaction,
                )
                .await?;

                let params = format!(
                    "{};*;{}:{}:{}:{}:{}:{}",
                    processValueId,
                    form.form_id.as_ref().unwrap(),
                    formValueId,
                    childFormValueId.unwrap(),
                    false.to_string(),
                    QueryType::QueryFormListResultData.to_string(),
                    QueryType::QueryFieldListResultData.to_string(),
                );

                let ref expressions = vec![params];
                let ref processes = readProcessTable(transaction).await?;

                let mut formRepository = Box::new(CoreDataRepository::default());
                CreateRecursiveFormFieldsByFormId(
                    processes,
                    expressions,
                    &mut formRepository,
                    transaction,
                )
                .await?;

                if let Ok(json) = formRepository.to_json(true) {
                    let formsResult = serde_json::from_str::<Vec<Form>>(&json);
                    if let Ok(form) = formsResult.as_ref() {
                        let persist = Box::new(PersistData {
                            data: Some(Box::new(form.first().unwrap().clone())),
                            error: None,
                        });
                        repository.persistence = Some(persist);
                    }
                }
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
