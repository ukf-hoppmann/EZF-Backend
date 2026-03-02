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
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let options = expressions[0].split_once(';');
    let includeInactives = if let Some(options) = options {
        options.1.parse::<bool>().unwrap_or(false)
    } else {
        false
    };

    let processes = readProcessTable(connector).await?;

    let mut filtered = Vec::default();

    if includeInactives {
        use std::collections::HashMap;

        let mut grouped: HashMap<String, (Option<DbState<DBProcess>>, Option<DbState<DBProcess>>)> =
            HashMap::new();

        // 1️⃣ Gruppieren nach process_name
        for p in processes {
            let key = p.process_name.clone();

            let entry = grouped.entry(key).or_insert((None, None));

            match p.active {
                true => entry.0 = Some(p),  // aktiver
                false => entry.1 = Some(p), // inaktiver
            }
        }

        for (_key, (active, inactive)) in grouped {
            match (active, inactive) {
                (Some(a), Some(i)) => {
                    // wenn inaktiver neuer als aktiver → nimm inaktiven
                    if i.changed_at > a.changed_at {
                        filtered.push(i);
                    } else {
                        filtered.push(a);
                    }
                }
                (Some(a), None) => filtered.push(a),
                (None, Some(i)) => filtered.push(i),
                (None, None) => {}
            }
        }
    } else {
        filtered = processes
            .into_iter()
            .filter(|p| p.active)
            .collect::<Vec<DbState<DBProcess>>>();
    }

    for processItem in filtered.iter() {
        let mut process = Box::new(Process::default());
        process.process_id = Some(processItem.id.clone());
        process.current_step = Some(1);
        process.active = Some(processItem.active);
        process.process_name = processItem.process_name.clone();
        repository.molgenDbData.push(process);
    }

    Ok(filtered)
}
