use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::users::DBUser,
};
use uuid::Uuid;
use welds::{
    connections::{mssql::MssqlClient, ExecuteResult},
    WeldsError,
};
use Common::Database::MsSql::ConnectionFactory::{executeScript, fetchData};
use Entities::{
    Data::Result::ResultData, Repositories::ResultDataRepository::ResultDataRepository,
};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) fn InsertOrUpdateFormValues(
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<ExecuteResult, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        connector,
    )?;

    let userId = user.first().unwrap().id.clone();
    let mut result = ExecuteResult::new(0);
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    let mut formvaluesExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertOrUpdateFormValues => {
                    formvaluesExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let paramStr = first.0.to_lowercase().trim().to_string();
    let params: Vec<_> = paramStr.split(';').collect();
    if 4 == params.len() {
        let processId = params[0].trim().to_string();
        let formId = params[1].trim().to_string();
        let patientId = params[2].trim().to_string();
        let _json = params[3].trim().to_string();

        result = executeScript(
            &formvaluesExpression,
            &[&processId, &formId, &patientId, &userId, &1],
            connector,
        )?;

        let res = Box::new(ResultData {
            id: Uuid::default(),
            result: format!("{} rows affected.", result.rows_affected()),
        });
        repository.result = Some(res);
    }

    Ok(result)
}
