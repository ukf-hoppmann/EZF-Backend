use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{
    Data::PatientCore::{Identifier, PatientCore, Sex},
    Repositories::CoreDataRepository::CoreDataRepository,
};

use crate::InternalData::Scheme::PatientListDataResult;

pub(crate) fn CreatePatientlist(
    expression: &str,
    repository: &mut Box<CoreDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<Vec<DbState<PatientListDataResult>>, WeldsError> {
    let params = &[];
    let results = fetchData::<PatientListDataResult>(expression, params, connector)?;
    for result in results.iter() {
        let mut patientCore = PatientCore::default();
        patientCore.id = result.id.clone();
        patientCore.first_name = result.first_name.as_ref().unwrap().clone();
        patientCore.last_name = result.last_name.as_ref().unwrap().clone();
        match result.sex.as_ref().unwrap().as_str() {
            "f" => patientCore.sex = Sex::Female,
            "m" => patientCore.sex = Sex::Male,
            _ => {}
        }
        patientCore.identifiers.push(Identifier {
            id: result.identifier_id.clone(),
            identifierType: result.identifier_type.as_ref().unwrap().clone(),
            value: result.identifier_value.as_ref().unwrap().clone(),
        });
        repository.molgenDbData.push(Box::new(patientCore));
    }
    Ok(results)
}
