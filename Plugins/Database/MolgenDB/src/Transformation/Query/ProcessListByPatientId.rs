use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{
    Data::PatientProcess::Process, Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

use crate::{
    DataAccess::{ProcessReader::PatientReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{process::DBProcess, users::DBUser, Scheme::ProcessListByPatientIdResultData},
};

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
        let patientId = expressions[0].clone();
        let expression =
            GetQueryExpression(&QueryType::QueryProcessListByPatientIdResultData.to_string())
                .unwrap();
        let formValues = fetchData::<ProcessListByPatientIdResultData>(
            &expression,
            &[&patientId, &userId],
            connector,
        )?;
        for formValue in formValues.iter() {
            let processId = formValue.processId.clone();
            let foundProcessOption = processes.iter().enumerate().find(|s| *s.1.id == processId);
            if let Some(foundProcess) = foundProcessOption {
                let mut process = Box::new(Process::default());
                process.process_id = foundProcess.1.id.clone();
                process.process_name = foundProcess.1.process_name.as_ref().unwrap().clone();
                repository.molgenDbData.push(process);
            }
        }
    }

    Ok(processes)
}
