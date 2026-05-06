/// Creates a list of template processes based on the provided expressions and updates the given repository.
///
/// # Arguments
///
/// * `expressions` - A slice of strings containing filter expressions. The first expression may include a flag to include inactive processes (e.g., "some;true").
/// * `repository` - A mutable reference to the `CoreDataRepository` where the resulting processes will be pushed.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DBProcess` on success, or a `WeldsError` on failure.
///
/// # Behavior
///
/// - Reads all processes from the database.
/// - If the `include_inactives` flag is set in the expressions, returns the latest process by name (including inactive ones).
/// - Otherwise, filters the processes to include only active ones.
/// - Updates the repository with the resulting processes.
///
/// # Errors
///
/// Returns a `WeldsError` if reading the process table fails.
use crate::{
    DataAccess::ProcessReader::ProcessReader::read_process_table,
    InternalData::process::DBProcess,
};
use Entities::{ Data::ProcessCore::Process, Repositories::CoreDataRepository::CoreDataRepository };
use std::collections::HashMap;
use welds::{ state::DbState, Client, WeldsError };

pub(crate) async fn create_template_process_list(
    expressions: &[String],
    repository: &mut CoreDataRepository,
    connector: &dyn Client
) -> Result<Vec<DBProcess>, WeldsError> {
    let include_inactives = expressions
        .first()
        .and_then(|expression| expression.split_once(';'))
        .and_then(|(_, include_inactives)| include_inactives.trim().parse::<bool>().ok())
        .unwrap_or(false);

    let processes = read_process_table(connector).await?;

    let filtered_processes = if include_inactives {
        latest_process_by_name(processes)
    } else {
        processes
            .into_iter()
            .map(|process| process.clone())
            .filter(|process| process.active)
            .collect()
    };

    for process_item in &filtered_processes {
        repository.molgenDbData.push(
            Box::new(Process {
                process_id: Some(process_item.id.clone()),
                current_step: Some(1),
                active: Some(process_item.active),
                process_name: process_item.process_name.clone(),
                ..Process::default()
            })
        );
    }

    Ok(filtered_processes)
}

fn latest_process_by_name(processes: Vec<DbState<DBProcess>>) -> Vec<DBProcess> {
    let mut grouped: HashMap<String, DBProcess> = HashMap::new();

    for process in processes {
        let key = process.process_name.clone();

        grouped
            .entry(key)
            .and_modify(|existing| {
                if process.changed_at > existing.changed_at {
                    *existing = process.clone();
                }
            })
            .or_insert(process.clone());
    }

    grouped.into_values().collect()
}

#[allow(non_snake_case)]
pub(crate) async fn CreateTemplateProcessList(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> Result<Vec<DBProcess>, WeldsError> {
    create_template_process_list(expressions.as_slice(), repository.as_mut(), connector).await
}
