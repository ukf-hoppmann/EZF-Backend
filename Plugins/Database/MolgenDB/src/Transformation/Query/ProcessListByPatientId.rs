/// Asynchronously creates a list of processes associated with a given patient ID.
///
/// This function retrieves all processes from the database and, if expressions are provided,
/// filters them by the patient ID specified in the first expression. It fetches process value
/// data related to the patient, matches them with the corresponding processes, and populates
/// the provided repository with detailed process information.
///
/// # Arguments
///
/// * `expressions` - A vector of strings containing query expressions. The first element is expected to be the patient ID.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting process data will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DbState<DBProcess>` on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns `WeldsError::RowNowFound` if no matching process values are found or if the expressions vector is empty.
///
/// # Example
///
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
