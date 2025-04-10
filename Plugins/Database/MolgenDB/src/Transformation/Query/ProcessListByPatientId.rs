use crate::{
    DataAccess::{ProcessReader::PatientReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{
        process::DBProcess, users::DBUser, Scheme::ProcessValueListByPatientIdResultData,
    },
};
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
            GetQueryExpression(&QueryType::QueryProcessValueListByPatientIdResultData.to_string())
                .unwrap();
        let processValues = fetchData::<ProcessValueListByPatientIdResultData>(
            &expression,
            &[&patientId, &userId],
            connector,
        )?;

        let foundProcessValues = processValues
            .iter()
            .enumerate()
            .filter(|s| s.1.patientId.eq(&patientId))
            .collect::<Vec<_>>();

        if !foundProcessValues.is_empty() {
            for processValue in foundProcessValues.iter() {
                let processId = processValue.1.processId.clone();
                let foundProcessOption =
                    processes.iter().enumerate().find(|s| *s.1.id == processId);
                if let Some(foundProcess) = foundProcessOption {
                    let mut process = Box::new(Process::default());
                    process.process_id = foundProcess.1.id.clone();
                    process.process_name = foundProcess.1.process_name.as_ref().unwrap().clone();
                    process.process_value_id = Some(processValue.1.id.clone());
                    repository.molgenDbData.push(process);
                }
            }

            return Ok(processes);
        }
    }

    Err(WeldsError::RowNowFound)
}
