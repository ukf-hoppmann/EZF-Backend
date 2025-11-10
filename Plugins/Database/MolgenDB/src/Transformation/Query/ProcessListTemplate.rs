/// Asynchronously creates a template list of processes by reading from the process table,
/// initializing new `Process` instances with default values and data from the database,
/// and pushing them into the repository's `molgenDbData` collection.
///
/// # Arguments
///
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where new processes will be stored.
/// * `connector` - A reference to a database client used to read the process table.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DbState<DBProcess>` on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if reading the process table fails.
///
/// # Side Effects
///
/// Modifies the `molgenDbData` field of the provided repository by pushing new `Process` instances.
use crate::{
    DataAccess::ProcessReader::ProcessReader::readProcessTable, InternalData::process::DBProcess,
};
use welds::{state::DbState, Client, WeldsError};
use Entities::{Data::ProcessCore::Process, Repositories::CoreDataRepository::CoreDataRepository};

pub(crate) async fn CreateTemplateProcessList(
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let processes = readProcessTable(connector).await?;

    for processItem in processes.iter() {
        let mut process = Box::new(Process::default());
        process.process_id = Some(processItem.id.clone());
        process.current_step = Some(1);
        process.active = processItem.active;
        process.process_name = processItem.process_name.as_ref().unwrap().clone();
        repository.molgenDbData.push(process);
    }

    Ok(processes)
}
