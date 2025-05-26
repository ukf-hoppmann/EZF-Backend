/// This module imports necessary components for patient list queries:
/// - `readPatientTable` from `PatientReader` for reading patient data from the database.
/// - `GetQueryExpression` from `SqlScripts` for constructing SQL query expressions.
/// - Data structures `DBPatient`, `DBUser`, and `PatientIdentifierListResultData` for handling internal patient and user data representations.
use crate::{
    DataAccess::{PatientReader::PatientReader::readPatientTable, SqlScripts::GetQueryExpression},
    InternalData::{patient::DBPatient, users::DBUser, Scheme::PatientIdentifierListResultData},
};
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{
    Data::PatientCore::{Identifier, PatientCore, Sex},
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

pub(crate) fn CreatePatientlist(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<Vec<DbState<DBPatient>>, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        connector,
    )?;

    let ref userId = user.first().unwrap().id;
    let ref expression = GetQueryExpression(&expressions[0]).unwrap();

    let patients = async_std::task::block_on(async {
        let result = readPatientTable(userId, connector).await;
        result
    })?;

    for patient in patients.iter() {
        let mut patientCore = PatientCore::default();
        patientCore.id = Some(patient.id.clone());
        patientCore.first_name = patient.first_name.as_ref().unwrap().clone();
        patientCore.last_name = patient.last_name.as_ref().unwrap().clone();
        patientCore.primary_hospital_id = patient.primary_hospital_id.as_ref().unwrap().clone();
        if patient.date_of_birth.is_some() {
            patientCore.birth_date =
                serde_json::Value::from(patient.date_of_birth.as_ref().unwrap().to_string());
        }
        match patient.sex.as_ref().unwrap().as_str() {
            "f" => patientCore.sex = Sex::Female,
            "m" => patientCore.sex = Sex::Male,
            _ => patientCore.sex = Sex::Unknown,
        }
        let patientIdentifiers = fetchData::<PatientIdentifierListResultData>(
            expression,
            &[&patient.id, userId],
            connector,
        )?;
        for patientIdentifier in patientIdentifiers.iter() {
            patientCore.identifiers.push(Identifier {
                identifierType: patientIdentifier.identifier_type.as_ref().unwrap().clone(),
                value: Some(patientIdentifier.identifier_value.as_ref().unwrap().clone()),
            });
        }
        repository.molgenDbData.push(Box::new(patientCore));
    }

    Ok(patients)
}
