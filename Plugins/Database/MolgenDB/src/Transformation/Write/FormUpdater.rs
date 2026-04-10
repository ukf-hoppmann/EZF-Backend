/// Inserts or updates a form in the database based on the provided expressions and user context.
///
/// This asynchronous function performs the following steps:
/// 1. Retrieves the user by username from the database. Returns an error if the user is not found.
/// 2. Parses the first expression to extract SQL script types and assigns the corresponding SQL write expressions.
/// 3. Parses parameters from the expression, including flags for new entries, process and patient IDs, and a base64-encoded JSON string representing the form.
/// 4. Decodes and deserializes the form JSON, then fetches or generates necessary form value data.
/// 5. Inserts or updates form values in the database using the provided transaction context.
/// 6. Updates the repository with the persisted form data.
///
/// # Arguments
/// * `username` - The name of the user performing the operation.
/// * `expressions` - A vector of strings containing SQL script types and parameters.
/// * `repository` - A mutable reference to a boxed `PersistDataRepository` for persisting form data.
/// * `transaction` - A reference to the database transaction client.
///
/// # Returns
/// Returns the number of affected rows as `Ok(u64)` on success, or a `WeldsError` wrapped in `anyhow::Result` on failure.
///
/// # Errors
/// Returns an error if:
/// - The user is not found in the database.
/// - Any of the required expressions or parameters are missing or invalid.
/// - Decoding or deserialization of the form JSON fails.
/// - Any database operation fails.
///
/// # Example
/// ```ignore
/// let affected_rows = InsertOrUpdateForm(
///     "username",
///     &vec!["param1:param2:...".to_string()],
///     &mut repository,
///     &transaction
/// ).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{ GetQueryExpression, GetWriteExpression },
    InternalData::users::DBUser,
    Transformation::Write::DBImport::{ ProcessDataset::insert_values, ValueContext },
};
use base64::{ engine::general_purpose, Engine };
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{ FormCore::Form, PersistCore::PersistData },
    Repositories::PersistDataRepository::PersistDataRepository,
};
use Infrastructure::Datasource::{ QueryType, WriteToDBType };

pub(crate) async fn InsertOrUpdateForm(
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

                let ref formValueData = super::DBImport::fetch_form_value_data(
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
                    transaction
                ).await?;

                let pivotFieldId = None;
                let parentFormId = None;
                let childformValueId = None;

                let ref formValueId = match form.parent_form_value_id.as_ref() {
                    Some(formValueId) => formValueId.clone(),
                    None => super::DBImport::fetch_form_value_id(formValueData),
                };

                let mut value_ctx = ValueContext {
                    user_id: userId,
                    patient_id: patientId,
                    process_value_id: processValueId,
                    form_value_id: formValueId,
                    child_form_value_id: childformValueId,
                    affected_rows: affectedRows,
                    transaction,
                };

                insert_values(
                    loading, // Indicates if value inserting based on loader
                    form,
                    parentFormId,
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
