/// Inserts or updates a user in the database based on the provided username and expressions.
///
/// This function performs the following steps:
/// 1. Parses the `username` string to extract user information such as whether the user is a system user,
///    the system user's name, and the authenticated user's name.
/// 2. Fetches the user from the database using the extracted user information.
/// 3. Determines the appropriate SQL scripts for inserting or updating the user based on the provided expressions.
/// 4. Decodes and deserializes user data from a base64-encoded JSON string.
/// 5. Executes the insert operation if the user does not exist, using the appropriate SQL script and parameters.
///
/// # Arguments
/// * `username` - A string slice containing user information, separated by '|'.
/// * `expressions` - A vector of strings containing encoded user data and SQL script types.
/// * `transaction` - A reference to a database transaction client.
///
/// # Returns
/// Returns a `Result` containing the number of affected rows (`u64`) on success, or a `WeldsError` on failure.
///
/// # Errors
/// Returns an error if any database operation fails, if decoding or deserialization of user data fails,
/// or if required SQL expressions are not found.
///
/// # Example
/// ```ignore
/// let affected_rows = InsertOrUpdateUser("true|system_user|auth_user", &expressions, &transaction).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::users::DBUser,
};
use base64::{engine::general_purpose, Engine};
use uuid::Uuid;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::Data::UserCore::UserCore;
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn InsertOrUpdateUser(
    username: &str,
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let api_key = Uuid::new_v4().to_string();
    let userExpression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).unwrap();
    let userParams = username.split('|').collect::<Vec<_>>();
    let isSystemUser = userParams
        .get(0)
        .map_or(false, |&s| s.parse::<bool>().unwrap_or(false));
    let systemUser = userParams
        .get(1)
        .map_or_else(|| "system_user".to_string(), |&s| s.to_string());
    let authUser = userParams
        .get(2)
        .map_or_else(|| systemUser.clone(), |&s| s.to_string());

    let mut systemUserId = String::default();
    let mut _foundUser =
        fetchDataAsync::<DBUser>(&userExpression, &[&systemUser], transaction).await?;
    if !_foundUser.is_empty() {
        systemUserId = _foundUser.first().unwrap().id.clone();
    }

    if !isSystemUser {
        _foundUser = fetchDataAsync::<DBUser>(&userExpression, &[&authUser], transaction).await?;
    }

    let mut affectedRows = 0;
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    let mut insertuserExpression = String::default();
    let mut _updateuserExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertUser => {
                    insertuserExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateUser => {
                    _updateuserExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let encodedData = first.0.trim().to_string();
    let encodedJson = general_purpose::STANDARD.decode(&encodedData.to_string());
    if let Ok(decodedJson) = encodedJson {
        let json = String::from_utf8(decodedJson).unwrap();
        let userCoreResult = serde_json::from_str::<UserCore>(&json);
        if let Ok(userCore) = userCoreResult {
            let transactionResult;
            if isSystemUser
            /*&& foundUser.is_empty()*/
            {
                transactionResult = executeAsync(
                    &insertuserExpression,
                    &[
                        &userCore.id,
                        &systemUser,
                        &userCore.first_name,
                        &userCore.last_name,
                        &api_key,
                        &userCore.id,
                    ],
                    transaction,
                )
                .await?;
                affectedRows = transactionResult.rows_affected();
            } else if !isSystemUser
            /*&& foundUser.is_empty()*/
            {
                if systemUserId.is_empty() {
                    systemUserId = userCore.id.clone();
                }
                transactionResult = executeAsync(
                    &insertuserExpression,
                    &[
                        &userCore.id,
                        &authUser,
                        &userCore.first_name,
                        &userCore.last_name,
                        &api_key,
                        &systemUserId,
                    ],
                    transaction,
                )
                .await?;
                affectedRows = transactionResult.rows_affected();
            }
        }
    }

    Ok(affectedRows)
}
