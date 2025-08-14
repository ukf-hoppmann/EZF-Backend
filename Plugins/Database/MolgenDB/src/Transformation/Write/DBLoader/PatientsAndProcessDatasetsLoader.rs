/// Loads patient and associated process datasets into the database.
///
/// This asynchronous function performs the following steps:
/// 1. Retrieves the user from the database using the provided `username`.
/// 2. Parses the first expression in the `expressions` vector to extract SQL script types.
/// 3. For each recognized `WriteToDBType`, retrieves the corresponding SQL write expression.
/// 4. Decodes the first parameter (expected to be a base64-encoded JSON string).
/// 5. Loads the patient data using the decoded JSON and the collected SQL expressions.
/// 6. Loads the associated process dataset for the patient using the same JSON and SQL expressions.
/// 7. Returns the total number of affected rows.
///
/// # Arguments
/// * `username` - The username of the user performing the operation.
/// * `expressions` - A vector of strings containing encoded expressions and SQL script types.
/// * `transaction` - A reference to the database transaction client.
///
/// # Returns
/// * `Ok(u64)` - The number of affected rows if the operation is successful.
/// * `Err(WeldsError)` - If any database or decoding error occurs.
///
/// # Errors
/// Returns an error if:
/// - The user cannot be found or fetched from the database.
/// - The base64 decoding or UTF-8 conversion fails.
/// - Any of the SQL expressions cannot be retrieved.
/// - The patient or process dataset loading fails.
///
/// # Panics
/// Panics if:
/// - The `expressions` vector is empty or the first element is not properly formatted.
/// - The decoded JSON is not valid UTF-8.
///
/// # Example
/// ```ignore
/// let affected_rows = LoadPatientAndProcessDatasets(
///     "username",
///     &vec!["base64json:InsertPatient:InsertProcess".to_string()],
///     &transaction
/// ).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::users::DBUser,
    Transformation::Write::DBLoader::{Patient::LoadPatient, ProcessDataset::LoadProcessDataset},
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn LoadPatientAndProcessDatasets(
    username: &str,
    expressions: &Vec<String>,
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

    let ref mut affectedRows = 0;
    let ref mut insertPatientExpression = String::default();
    let ref mut updatePatientExpression = String::default();
    let ref mut insertPatientIdentifierExpression = String::default();
    let ref mut updatePatientIdentifierExpression = String::default();
    let ref mut insertFormExpression = String::default();
    let ref mut insertFieldExpression = String::default();
    let ref mut insertProcessExpression = String::default();
    let ref mut insertEnumOptionExpression = String::default();
    let ref mut insertFormFieldExpression = String::default();
    let ref mut insertProcessFormsExpression = String::default();
    let ref mut insertFormValuesExpression = String::default();
    let ref mut updateFormValuesExpression = String::default();
    let ref mut insertProcessValuesExpression = String::default();
    let ref mut updateProcessValuesExpression = String::default();

    let ref userId = user.first().unwrap().id;
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertPatient => {
                    *insertPatientExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdatePatient => {
                    *updatePatientExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertPatientIdentifier => {
                    *insertPatientIdentifierExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdatePatientIdentifier => {
                    *updatePatientIdentifierExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertForm => {
                    *insertFormExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertProcess => {
                    *insertProcessExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertField => {
                    *insertFieldExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertEnumOption => {
                    *insertEnumOptionExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertFormField => {
                    *insertFormFieldExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertProcessForms => {
                    *insertProcessFormsExpression = GetWriteExpression(expression).unwrap();
                }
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

                _ => unimplemented!(),
            }
        }
    }

    let param = first.0.trim().to_string();
    let encodedJson = general_purpose::STANDARD.decode(&param);
    if let Ok(decodedJson) = encodedJson {
        let json = String::from_utf8(decodedJson).unwrap();

        let ref mut patientId = LoadPatient(
            &json,
            userId,
            insertPatientExpression,
            updatePatientExpression,
            insertPatientIdentifierExpression,
            updatePatientIdentifierExpression,
            affectedRows,
            transaction,
        )
        .await?;

        LoadProcessDataset(
            &json,
            patientId,
            userId,
            insertProcessExpression,
            insertFormExpression,
            insertProcessFormsExpression,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFormFieldExpression,
            insertFormValuesExpression,
            updateFormValuesExpression,
            insertProcessValuesExpression,
            updateProcessValuesExpression,
            affectedRows,
            transaction,
        )
        .await?;
    }

    Ok(*affectedRows)
}
