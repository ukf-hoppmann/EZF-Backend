/// Inserts or updates a user in the database based on the provided username and expressions.
///
/// This function performs the following steps:
/// 1. Generates a new API key for the user.
/// 2. Parses the `username` string, which is expected to be a pipe-separated value containing:
///    - A boolean indicating if the user is a system user,
///    - The system user's name,
///    - The authenticated user's name.
/// 3. Fetches the system user from the database. If the user is not a system user, fetches the authenticated user.
/// 4. Parses the first expression to determine which SQL scripts to use for insertion or update.
/// 5. Decodes the base64-encoded user data and deserializes it into a `UserCore` struct.
/// 6. Executes the appropriate SQL script to insert or update the user in the database, using the provided transaction.
/// 7. Returns the number of affected rows.
///
/// # Arguments
///
/// * `username` - A pipe-separated string containing user information.
/// * `expressions` - A vector of strings representing encoded user data and SQL script types.
/// * `transaction` - A reference to a database transaction client.
///
/// # Returns
///
/// Returns a `Result` containing the number of affected rows (`u64`) on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if any of the following occur:
/// - SQL script retrieval fails,
/// - Base64 decoding or JSON deserialization fails,
/// - Database operations fail.
///
/// # Example
///
/// ```rust
/// let affected = InsertOrUpdateUser("true|sysuser|authuser", &expressions, transaction).await?;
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
        .map_or_else(|| Common::User::SYSSUSER.to_string(), |&s| s.to_string());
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
    let decodedJsonResult = general_purpose::STANDARD.decode(&encodedData.to_string());
    if let Ok(decodedJson) = decodedJsonResult {
        let json = String::from_utf8(decodedJson).unwrap();
        let userCoreResult = serde_json::from_str::<UserCore>(&json);
        if let Ok(userCore) = userCoreResult {
            let transactionResult;
            if isSystemUser {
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
            } else {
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
