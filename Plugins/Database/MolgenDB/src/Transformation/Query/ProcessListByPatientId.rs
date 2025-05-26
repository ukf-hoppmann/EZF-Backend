/// This module provides functionality for processing and querying lists of processes by patient ID.
///
/// # Imports
/// - `readProcessTable`: Reads process data from the database.
/// - `GetQueryExpression`: Retrieves SQL query expressions.
/// - `DBProcess`, `DBUser`: Internal data structures representing processes and users.
/// - `ProcessValueIdByPatientIdResultData`: Data structure for results mapping process value IDs by patient ID.
use crate::{
    DataAccess::{ProcessReader::ProcessReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{
        process::DBProcess, users::DBUser, Scheme::ProcessValueIdByPatientIdResultData,
    },
};
use serde_json::Value;
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{Data::ProcessCore::Process, Repositories::CoreDataRepository::CoreDataRepository};
use Infrastructure::Datasource::QueryType;

pub(crate) fn CreateProcessListByPatientId(
    expressions: &Vec<String>,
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

    if !expressions.is_empty() {
        let patientId = expressions[0].to_lowercase().trim().to_string();
        let expression =
            GetQueryExpression(&QueryType::QueryProcessValueIdByPatientIdResultData.to_string())
                .unwrap();
        let processValues = fetchData::<ProcessValueIdByPatientIdResultData>(
            &expression,
            &[&patientId, &userId],
            connector,
        )?;

        if !processValues.is_empty() {
            for processValue in processValues.iter() {
                let processId = processValue.processId.clone();
                let foundProcessOption =
                    processes.iter().enumerate().find(|s| *s.1.id == processId);
                if let Some(foundProcess) = foundProcessOption {
                    let mut process = Box::new(Process::default());
                    process.process_id = foundProcess.1.id.clone();
                    process.process_name = foundProcess.1.process_name.as_ref().unwrap().clone();
                    process.process_value_id = Some(processValue.id.clone());
                    process.created_at = Value::from(processValue.createdAt.to_string());
                    repository.molgenDbData.push(process);
                }
            }

            return Ok(processes);
        }
    }

    Err(WeldsError::RowNowFound)
}
