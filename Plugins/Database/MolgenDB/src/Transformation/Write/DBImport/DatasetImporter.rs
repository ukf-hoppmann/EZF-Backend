/// Imports a dataset into the database for a given user.
///
/// This asynchronous function performs the following steps:
/// 1. Retrieves the user by username from the database.
/// 2. Parses the provided expressions to extract SQL write expressions for various database operations.
/// 3. Decodes the first parameter (expected to be a base64-encoded JSON string).
/// 4. Imports patient data using the decoded JSON and the relevant SQL expressions.
/// 5. Imports process dataset data using the same JSON and additional SQL expressions.
///
/// # Arguments
/// * `username` - The username of the user performing the import.
/// * `expressions` - A vector of strings containing encoded parameters and SQL expression types.
/// * `transaction` - A reference to a database client/transaction for executing queries.
///
/// # Returns
/// * `Ok(u64)` - The number of affected rows if the import is successful.
/// * `Err(WeldsError)` - An error if the user is not found or if any database operation fails.
///
/// # Errors
/// Returns an error if:
/// - The user is not found in the database.
/// - Any of the required SQL expressions cannot be retrieved.
/// - Decoding or parsing the JSON fails.
/// - Any database operation fails.
///
/// # Example
/// ```ignore
/// let affected_rows = DatasetImport("alice", &expressions, &transaction).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::users::DBUser,
    Transformation::Write::DBImport::{
        Patient::ImportPatient, ProcessDataset::ImportProcessDataset,
    },
};
use base64::{engine::general_purpose, Engine};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::{QueryType, WriteToDBType};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Creator {
    pub id: String,
    #[serde(rename = "username")]
    pub username: String,
    #[serde(rename = "first_name")]
    pub first_name: String,
    #[serde(rename = "last_name")]
    pub last_name: String,
    #[serde(rename = "api_key")]
    pub api_key: Option<String>,
    #[serde(rename = "created_by")]
    pub created_by: String,
    #[serde(rename = "created_at")]
    pub created_at: NaiveDateTime,
    #[serde(rename = "changed_at")]
    pub changed_at: NaiveDateTime,
}

pub(crate) async fn DatasetImport(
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
    let ref mut insertFieldOptionExpression = String::default();
    let ref mut insertFormFieldExpression = String::default();
    let ref mut insertProcessFormsExpression = String::default();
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

        let ref mut patientId = ImportPatient(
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

        ImportProcessDataset(
            &json,
            patientId,
            userId,
            insertProcessExpression,
            insertFormExpression,
            insertProcessFormsExpression,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFieldOptionExpression,
            insertFormFieldExpression,
            insertFormValuesExpression,
            insertFormFormValuesExpression,
            insertProcessValuesExpression,
            updateProcessValuesExpression,
            affectedRows,
            transaction,
        )
        .await?;
    }

    Ok(*affectedRows)
}
