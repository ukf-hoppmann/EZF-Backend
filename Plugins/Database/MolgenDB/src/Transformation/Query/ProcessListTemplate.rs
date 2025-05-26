/// This module imports necessary components for processing and querying the process list template.
///
/// - `readProcessTable` from `ProcessReader`: Used to read data from the process table.
/// - `GetQueryExpression` from `SqlScripts`: Provides SQL query expressions.
/// - `DBProcess` from `InternalData::process`: Represents a database process entity.
/// - `DBUser` from `InternalData::users`: Represents a database user entity.
use crate::{
    DataAccess::{ProcessReader::ProcessReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{process::DBProcess, users::DBUser},
};
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{Data::ProcessCore::Process, Repositories::CoreDataRepository::CoreDataRepository};
use Infrastructure::Datasource::QueryType;

pub(crate) fn CreateTemplateProcessList(
    repository: &mut Box<CoreDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        connector,
    )?;

    let userId = user.first().unwrap().id.clone();
    let processes = async_std::task::block_on(async {
        let result = readProcessTable(&userId, connector).await;
        result
    })?;

    for processItem in processes.iter() {
        let mut process = Box::new(Process::default());
        process.process_id = processItem.id.clone();
        process.process_name = processItem.process_name.as_ref().unwrap().clone();
        repository.molgenDbData.push(process);
    }

    Ok(processes)
}
