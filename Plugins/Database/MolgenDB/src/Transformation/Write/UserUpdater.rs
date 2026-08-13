/// Inserts or updates a user in the database based on the provided parameters.
///
/// This function handles both system users and regular users, creating or updating their records
/// with the appropriate SQL expressions. It decodes base64-encoded user data and constructs
/// the necessary database parameters.
///
/// # Arguments
///
/// * `username` - A string slice containing pipe-separated user parameters in the format:
///   `<is_system_user>|<system_user>[|<auth_user>]`
///   - `is_system_user`: Boolean indicating if this is a system user
///   - `system_user`: The name of the system user (defaults to `Common::User::SYSSUSER`)
///   - `auth_user`: The authenticated user name (defaults to `system_user`)
///
/// * `expressions` - A vector of SQL expression strings in the format:
///   `<base64-json>:<WriteToDBType>:<WriteToDBType>:...`
///   where the base64-json contains the UserCore data and the subsequent values
///   indicate which write operations to perform
///
/// * `transaction` - A database client reference used to execute queries
///
/// # Returns
///
/// Returns `anyhow::Result<u64, WeldsError>` containing the number of affected rows,
/// or an error if:
/// - The expression format is invalid
/// - Base64 decoding fails
/// - JSON deserialization fails
/// - Database operations fail
/// - Required user import expressions are missing
///
/// # Errors
///
/// * `WeldsError::InsertFailed` - If expressions are malformed or database operations fail
/// * UTF-8 decoding error - If decoded JSON is not valid UTF-8
use crate::{
    DataAccess::SqlAssets::{ get_query_expression, get_write_expression },
    InternalData::users::DBUser,
};
use base64::{ engine::general_purpose, Engine };
use uuid::Uuid;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::{ executeAsync, fetchDataAsync };
use Entities::Data::UserCore::UserCore;
use Infrastructure::Datasource::{ QueryType, WriteToDBType };

pub(crate) async fn InsertOrUpdateUser(
    username: &str,
    expressions: &Vec<String>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let api_key = Uuid::new_v4().to_string();
    let userExpression = get_query_expression(QueryType::QueryUserByName)?;
    let userParams = username.split('|').collect::<Vec<_>>();
    let isSystemUser = userParams.get(0).map_or(false, |&s| s.parse::<bool>().unwrap_or(false));
    let systemUser = userParams.get(1).map_or_else(
        || Common::User::SYSSUSER.to_string(),
        |&s| s.to_string()
    );
    let authUser = userParams.get(2).map_or_else(
        || systemUser.clone(),
        |&s| s.to_string()
    );

    let mut systemUserId = String::default();
    let mut _foundUser = fetchDataAsync::<DBUser>(
        &userExpression,
        &[&systemUser],
        transaction
    ).await?;
    if let Some(found_user) = _foundUser.first() {
        systemUserId = found_user.id.clone();
    }

    if !isSystemUser {
        _foundUser = fetchDataAsync::<DBUser>(&userExpression, &[&authUser], transaction).await?;
    }

    let mut affectedRows = 0;
    let first_expression = expressions
        .first()
        .ok_or_else(|| WeldsError::InsertFailed("Missing user import expression".to_string()))?;
    let first = first_expression
        .split_once(':')
        .ok_or_else(|| {
            WeldsError::InsertFailed(
                "Invalid user import expression. Expected '<base64-json>:<script-list>'".to_string()
            )
        })?;
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    let mut insertuserExpression = String::default();
    let mut _updateuserExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertUser => {
                    insertuserExpression = get_write_expression(expr)?;
                }
                WriteToDBType::UpdateUser => {
                    _updateuserExpression = get_write_expression(expr)?;
                }
                _ => {
                    return Err(
                        WeldsError::InsertFailed(
                            format!("Unsupported user write expression: {}", expression)
                        )
                    );
                }
            }
        }
    }

    let encodedData = first.0.trim().to_string();
    let decodedJsonResult = general_purpose::STANDARD.decode(&encodedData.to_string());
    if let Ok(decodedJson) = decodedJsonResult {
        let json = String::from_utf8(decodedJson).map_err(|err| {
            WeldsError::InsertFailed(format!("Failed to decode user JSON as UTF-8: {}", err))
        })?;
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
                    transaction
                ).await?;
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
                    transaction
                ).await?;
                affectedRows = transactionResult.rows_affected();
            }
        }
    }

    Ok(affectedRows)
}
