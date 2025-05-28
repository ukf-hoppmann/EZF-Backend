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
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let defaultuser = fetchData::<DBUser>(
        &userExpression,
        &[&Entities::DEFAULT_USERNAME.to_string()],
        transaction,
    )?;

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

    let param = first.0.trim().to_string();
    let encodedJson = general_purpose::STANDARD.decode(&param.to_string());
    if let Ok(decodedJson) = encodedJson {
        let json = String::from_utf8(decodedJson).unwrap();
        let userCoreResult = serde_json::from_str::<UserCore>(&json);
        if let Ok(userCore) = userCoreResult {
            let transactionResult;
            let username = format!("{},{}", userCore.user_name, userCore.user_id);
            if defaultuser.is_empty() {
                transactionResult = executeAsync(
                    &insertuserExpression,
                    &[
                        &userCore.id,
                        &username,
                        &userCore.first_name,
                        &userCore.last_name,
                        &userCore.id,
                    ],
                    transaction,
                )
                .await?;
            } else {
                let userId = defaultuser.first().unwrap().id.clone();
                transactionResult = executeAsync(
                    &insertuserExpression,
                    &[
                        &userCore.id,
                        &username,
                        &userCore.first_name,
                        &userCore.last_name,
                        &userId,
                    ],
                    transaction,
                )
                .await?;
            }
            affectedRows = transactionResult.rows_affected();
        }
    }

    Ok(affectedRows)
}
