/// This module imports necessary components for user update operations:
/// - `GetQueryExpression` and `GetWriteExpression` from `DataAccess::SqlScripts` for building SQL queries and write expressions.
/// - `DBUser` from `InternalData::users` representing the database user entity.
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::users::DBUser,
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchData};
use Entities::Data::UserCore::UserCore;
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn InsertOrUpdateUser(
    username: &str,
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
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
    let mut foundUser = fetchData::<DBUser>(&userExpression, &[&systemUser], transaction)?;
    if !foundUser.is_empty() {
        systemUserId = foundUser.first().unwrap().id.clone();
    }

    if !isSystemUser {
        foundUser = fetchData::<DBUser>(&userExpression, &[&authUser], transaction)?;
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
            if isSystemUser && foundUser.is_empty() {
                transactionResult = executeAsync(
                    &insertuserExpression,
                    &[
                        &userCore.id,
                        &systemUser,
                        &userCore.first_name,
                        &userCore.last_name,
                        &userCore.id,
                    ],
                    transaction,
                )
                .await?;
                affectedRows = transactionResult.rows_affected();
            } else if !isSystemUser && foundUser.is_empty() {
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
