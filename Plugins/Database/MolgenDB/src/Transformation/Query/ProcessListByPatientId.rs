/// Asynchronously creates a list of processes filtered by patient ID.
///
/// This function reads the process table using the provided database connector,
/// then, if expressions are provided, it extracts the patient ID from the first expression,
/// constructs a query to fetch process value data associated with that patient,
/// and matches the results with the existing processes. For each matching process,
/// it creates a new `Process` instance, populates its fields, and pushes it to the repository's
/// `molgenDbData` collection. If no matching process values are found, or if no expressions are provided,
/// it returns a `RowNowFound` error.
///
/// # Arguments
/// * `expressions` - A vector of strings containing query expressions, where the first element is expected to be the patient ID.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting processes will be stored.
/// * `connector` - A reference to a database client used for querying.
///
/// # Returns
/// * `Ok(Vec<DbState<DBProcess>>)` - A vector of database process states if successful.
/// * `Err(WeldsError)` - Returns `RowNowFound` if no matching process values are found.
///
/// # Errors
/// Returns an error if database operations fail or if no matching process values are found.
///
/// # Example
/// ```rust
/// let result = CreateProcessListByPatientId(&expressions, &mut repository, connector).await;
/// ```
use crate::{
    DataAccess::{ProcessReader::ProcessReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{process::DBProcess, Scheme::ProcessValueIdByPatientIdResultData},
};
use serde_json::Value;
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{Data::ProcessCore::Process, Repositories::CoreDataRepository::CoreDataRepository};
use Infrastructure::Datasource::QueryType;

pub(crate) async fn CreateProcessListByPatientId(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let processes = readProcessTable(connector).await?;

    if !expressions.is_empty() {
        let patientId = expressions[0].to_lowercase().trim().to_string();
        let expression =
            GetQueryExpression(&QueryType::QueryProcessValueIdByPatientIdResultData.to_string())
                .unwrap();
        let processValues = fetchDataAsync::<ProcessValueIdByPatientIdResultData>(
            &expression,
            &[&patientId],
            connector,
        )
        .await?;

        if !processValues.is_empty() {
            for processValue in processValues.iter() {
                let processId = processValue.processId.clone();
                let foundProcessOption =
                    processes.iter().enumerate().find(|s| *s.1.id == processId);
                if let Some(foundProcess) = foundProcessOption {
                    let mut process = Box::new(Process::default());
                    process.process_id = Some(foundProcess.1.id.clone());
                    process.process_name = foundProcess.1.process_name.as_ref().unwrap().clone();
                    process.current_step = Some(processValue.currentStep);
                    process.process_value_id = Some(processValue.id.clone());
                    process.created_at = Value::from(processValue.createdAt.to_string());
                    process.active = Some(processValue.active);
                    repository.molgenDbData.push(process);
                }
            }

            return Ok(processes);
        }
    }

    Err(WeldsError::RowNowFound)
}
