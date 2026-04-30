/// Imports a dataset into the database for a given user.
///
/// This asynchronous function performs the following steps:
/// 1. Retrieves the user from the database using the provided `username`.
/// 2. Parses the first expression in `expressions` to determine the required SQL write operations.
/// 3. For each recognized `WriteToDBType`, retrieves the corresponding SQL script.
/// 4. Decodes the first parameter (expected to be a base64-encoded JSON string).
/// 5. Imports the patient data using the decoded JSON and the prepared SQL scripts.
/// 6. Imports the process dataset associated with the patient.
/// 7. Returns the number of affected rows.
///
/// # Arguments
/// * `username` - The name of the user performing the import.
/// * `expressions` - A vector of strings containing import expressions and parameters.
/// * `transaction` - A reference to the database client/transaction.
///
/// # Returns
/// * `Ok(u64)` - The number of affected rows if the import is successful.
/// * `Err(WeldsError)` - If the user is not found or any database operation fails.
///
/// # Errors
/// Returns an error if:
/// - The user is not found in the database.
/// - Any of the required SQL scripts cannot be retrieved.
/// - The base64 decoding or JSON parsing fails.
/// - Any database operation fails.
///
/// # Example
/// ```ignore
/// let affected = DatasetImport("alice", &expressions, &transaction).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{ GetQueryExpression, GetWriteExpression },
    InternalData::users::DBUser,
    Transformation::Write::DBImport::{
        Patient::ImportPatient,
        ProcessDataset::import_process_dataset,
    },
};
use base64::{ engine::general_purpose, Engine };
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::{ QueryType, WriteToDBType };

pub(crate) async fn DatasetImport(
    username: &str,
    expressions: &Vec<String>,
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

    let ref mut affectedRows = 0;
    let ref mut insertPatientExpression = String::default();
    let ref mut updatePatientExpression = String::default();
    let ref mut insertPatientIdentifierExpression = String::default();
    let ref mut updatePatientIdentifierExpression = String::default();
    let ref mut insertFormExpression = String::default();
    let ref mut insertFieldExpression = String::default();
    let ref mut insertProcessExpression = String::default();
    let ref mut insertEnumOptionExpression = String::default();
    let ref mut insertFieldOptionExpression = String::default();
    let ref mut insertFormFieldExpression = String::default();
    let ref mut insertProcessFormsExpression = String::default();
    let ref mut insertFormFormFieldsExpression = String::default();
    let ref mut updateFormFormFieldsExpression = String::default();

    let ref mut insertProcessValuesExpression = String::default();
    let ref mut updateProcessValuesExpression = String::default();
    let ref mut insertFormValuesExpression = String::default();
    let ref mut updateFormValuesExpression = String::default();
    let ref mut insertFormFormValuesExpression = String::default();
    let ref mut updateFormFormValuesExpression = String::default();

    let ref mut userId = user.first().unwrap().id.clone();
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
                WriteToDBType::InsertFieldOption => {
                    *insertFieldOptionExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertFormField => {
                    *insertFormFieldExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertProcessForms => {
                    *insertProcessFormsExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertFormFormFields => {
                    *insertFormFormFieldsExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateFormFormFields => {
                    *updateFormFormFieldsExpression = GetWriteExpression(expression).unwrap();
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

    let param = first.0.trim().to_string();
    let encodedJson = general_purpose::STANDARD.decode(&param);
    if let Ok(decodedJson) = encodedJson {
        let json = String::from_utf8(decodedJson).unwrap();

        let loading = true;

        let ref mut patientId = ImportPatient(
            &json,
            userId,
            insertPatientExpression,
            updatePatientExpression,
            insertPatientIdentifierExpression,
            updatePatientIdentifierExpression,
            affectedRows,
            transaction
        ).await?;

        import_process_dataset(
            &json,
            loading,
            patientId,
            userId,
            insertProcessExpression,
            insertFormExpression,
            insertProcessFormsExpression,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFieldOptionExpression,
            insertFormFieldExpression,
            insertFormFormFieldsExpression,
            updateFormFormFieldsExpression,
            insertFormValuesExpression,
            insertProcessValuesExpression,
            updateProcessValuesExpression,
            affectedRows,
            transaction
        ).await?;
    }

    Ok(*affectedRows)
}
