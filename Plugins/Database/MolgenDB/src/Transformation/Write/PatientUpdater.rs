use crate::{DataAccess::SqlScripts::GetQueryExpression, InternalData::users::DBUser};
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn InsertOrUpdatePatient(
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        transaction,
    )?;

    let userId = user.first().unwrap().id.clone();
    let mut affectedRows = 0;
    Ok(affectedRows)
}
