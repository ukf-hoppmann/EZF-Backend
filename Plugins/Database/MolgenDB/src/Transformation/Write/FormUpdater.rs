/// Inserts or updates a form in the database based on the provided expressions and user information.
///
/// This asynchronous function performs the following steps:
/// 1. Fetches the user by username. Returns an error if the user is not found.
/// 2. Parses the provided expressions to determine which SQL scripts to use for insert/update operations.
/// 3. Decodes and deserializes the form data from a base64-encoded JSON string.
/// 4. Depending on the parsed parameters, either inserts or updates process and form values in the database.
/// 5. Updates the repository with the persisted form data if the operation is successful.
///
/// # Arguments
/// * `username` - The name of the user performing the operation.
/// * `expressions` - A vector of strings containing encoded parameters and SQL script identifiers.
/// * `repository` - A mutable reference to a `PersistDataRepository` for storing the result.
/// * `transaction` - A reference to the database client/transaction context.
///
/// # Returns
/// * `Ok(u64)` - The number of affected rows if the operation is successful.
/// * `Err(WeldsError)` - An error if the user is not found or if any database operation fails.
///
/// # Errors
/// Returns a `WeldsError::InsertFailed` if:
/// - The user is not found.
/// - Any of the required field values could not be set during data persistence.
/// - Any database operation fails.
///
/// # Panics
/// This function may panic if:
/// - The expressions vector is empty or not in the expected format.
/// - The base64 decoding or JSON deserialization fails unexpectedly.
///
/// # Example
/// ```ignore
/// let affected_rows = InsertOrUpdateForm(
///     "username",
///     &vec!["params:InsertProcessValues:UpdateProcessValues".to_string()],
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
        Query::FormFieldsByFormId::CreateFormFieldsByFormId,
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

                let childformValueId = None;
                let ref formValueId = match form.parent_form_value_id.as_ref() {
                    Some(formValueId) => formValueId.clone(),
                    None => crate::Transformation::Write::DBImport::FetchFormValueId(formValueData),
                };

                InsertValues(
                    loading, // Indicates if value inserting based on loader
                    &mut hasErrors,
                    form,
                    userId,
                    patientId,
                    processValueId,
                    formValueId,
                    childformValueId,
                    insertFormFormValuesExpression,
                    affectedRows,
                    transaction,
                )
                .await?;

                let params = format!(
                    "{};*;{}:{}:{}:{}",
                    processValueId,
                    form.form_id.as_ref().unwrap(),
                    false.to_string(),
                    QueryType::QueryFormListResultData.to_string(),
                    QueryType::QueryFieldListResultData.to_string(),
                );

                let ref expressions = vec![params];
                let ref processes = readProcessTable(transaction).await?;

                let mut formRepository = Box::new(CoreDataRepository::default());
                CreateFormFieldsByFormId(processes, expressions, &mut formRepository, transaction)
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
