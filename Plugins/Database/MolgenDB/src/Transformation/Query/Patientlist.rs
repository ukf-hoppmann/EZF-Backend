use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::PatientListResultData,
};
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{
    Data::PatientCore::{Identifier, PatientCore, Sex},
    Repositories::CoreDataRepository::CoreDataRepository,
};

pub(crate) fn CreatePatientlist(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<Vec<DbState<PatientListResultData>>, WeldsError> {
    let ref expression = GetQueryExpression(&expressions[0]).unwrap();
    let results = fetchData::<PatientListResultData>(expression, &[], connector)?;
    for result in results.iter() {
        let mut patientCore = PatientCore::default();
        patientCore.id = result.identifier_id.clone();
        patientCore.first_name = result.first_name.as_ref().unwrap().clone();
        patientCore.last_name = result.last_name.as_ref().unwrap().clone();
        if result.birth_date.is_some() {
            patientCore.birth_date =
                serde_json::Value::from(result.birth_date.as_ref().unwrap().to_string());
        }
        match result.sex.as_ref().unwrap().as_str() {
            "f" => patientCore.sex = Sex::Female,
            "m" => patientCore.sex = Sex::Male,
            _ => {}
        }
        patientCore.identifiers.push(Identifier {
            identifierType: result.identifier_type.as_ref().unwrap().clone(),
            value: result.identifier_value.as_ref().unwrap().clone(),
        });
        repository.molgenDbData.push(Box::new(patientCore));
    }
    Ok(results)
}
