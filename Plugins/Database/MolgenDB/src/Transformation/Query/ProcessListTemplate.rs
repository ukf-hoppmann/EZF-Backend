/// This module imports necessary components for processing and querying the process list template.
///
/// - `readProcessTable` from `ProcessReader`: Used to read data from the process table.
/// - `GetQueryExpression` from `SqlScripts`: Provides SQL query expressions.
/// - `DBProcess` from `InternalData::process`: Represents a database process entity.
/// - `DBUser` from `InternalData::users`: Represents a database user entity.
use crate::{
    DataAccess::ProcessReader::ProcessReader::readProcessTable, InternalData::process::DBProcess,
};
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Entities::{Data::ProcessCore::Process, Repositories::CoreDataRepository::CoreDataRepository};

pub(crate) fn CreateTemplateProcessList(
    repository: &mut Box<CoreDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let processes = async_std::task::block_on(async {
        let result = readProcessTable(connector).await;
        result
    })?;

    for processItem in processes.iter() {
        let mut process = Box::new(Process::default());
        process.process_id = processItem.id.clone();
        process.current_step = Some(1);
        process.process_name = processItem.process_name.as_ref().unwrap().clone();
        repository.molgenDbData.push(process);
    }

    Ok(processes)
}
