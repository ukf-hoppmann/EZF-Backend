/// Creates a list of processes associated with a given patient ID.
///
/// This asynchronous function retrieves process data for a specific patient by:
/// 1. Extracting the patient ID from the provided `expressions`.
/// 2. Fetching the SQL query expression for retrieving process value IDs by patient ID.
/// 3. Reading the process table from the database.
/// 4. Fetching process value data for the patient.
/// 5. Mapping the fetched process values to process entities and storing them in the repository.
///
/// # Arguments
/// * `expressions` - A slice of strings, where the first element is expected to be the patient ID.
/// * `repository` - A mutable reference to the core data repository where results will be stored.
/// * `connector` - A database client used for executing queries.
///
/// # Returns
/// Returns a `Result` containing a vector of `DbState<DBProcess>` on success, or a `WeldsError` on failure.
///
/// # Errors
/// Returns `WeldsError::RowNowFound` if the patient ID is missing or no process values are found.
/// Returns `WeldsError::InsertFailed` if the required SQL script is not found.
/// Propagates errors from database operations.
///
/// # Example
/// ```ignore
/// let result = create_process_list_by_patient_id(&expressions, &mut repository, connector).await;
/// ```
use crate::{
    DataAccess::{
        ProcessReader::ProcessReader::read_process_table,
        SqlScripts::GetQueryExpression,
    },
    InternalData::{ Scheme::ProcessValueIdByPatientIdResultData, process::DBProcess },
};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{ Data::ProcessCore::Process, Repositories::CoreDataRepository::CoreDataRepository };
use Infrastructure::Datasource::QueryType;
use std::collections::HashMap;
use welds::{ state::DbState, Client, WeldsError };

pub(crate) async fn create_process_list_by_patient_id(
    expressions: &[String],
    repository: &mut CoreDataRepository,
    connector: &dyn Client
) -> Result<Vec<DbState<DBProcess>>, WeldsError> {
    let patient_id = expressions
        .first()
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
        .ok_or(WeldsError::RowNowFound)?;

    let query_expression = GetQueryExpression(
        &QueryType::QueryProcessValueIdByPatientIdResultData.to_string()
    ).ok_or_else(|| {
        WeldsError::InsertFailed(
            "SQL script 'QueryProcessValueIdByPatientIdResultData' not found".to_string()
        )
    })?;

    let processes = read_process_table(connector).await?;

    let process_values = fetchDataAsync::<ProcessValueIdByPatientIdResultData>(
        &query_expression,
        &[&patient_id],
        connector
    ).await?;

    if process_values.is_empty() {
        return Err(WeldsError::RowNowFound);
    }

    let processes_by_id: HashMap<_, _> = processes
        .iter()
        .map(|process| (process.id.clone(), process))
        .collect();

    // TODO GKO We need initialCreatedAt in the process value query to be able to set it here in the process, otherwise we would need to fetch it for each process separately which would be a performance issue.
    for process_value in &process_values {
        let Some(found_process) = processes_by_id.get(&process_value.processId) else {
            continue;
        };

        let mut process = Process {
            process_id: Some(found_process.id.clone()),
            process_name: found_process.process_name.clone(),
            current_step: Some(process_value.currentStep),
            process_value_id: Some(process_value.id.clone()),
            active: Some(process_value.active),
            ..Default::default()
        };

        process.initial_created_at = if process.process_value_id.as_ref().is_some() {
            let value_id = process.process_value_id.as_ref().unwrap();
            super::get_initial_created_timestamp(
                &crate::DataAccess::get_query_expression(
                    QueryType::QueryInitialCreatedAtByProcessValueIdResultData
                )?,
                value_id,
                connector
            ).await?
        } else {
            None
        };

        repository.molgenDbData.push(Box::new(process));
    }

    Ok(processes)
}

#[allow(non_snake_case)]
pub(crate) async fn CreateProcessListByPatientId(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> Result<Vec<DbState<DBProcess>>, WeldsError> {
    create_process_list_by_patient_id(expressions.as_slice(), repository.as_mut(), connector).await
}
