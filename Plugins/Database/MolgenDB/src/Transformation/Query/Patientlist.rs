use std::sync::OnceLock;

/// This module imports necessary components for patient list queries:
/// - `readPatientTable` from `PatientReader` for reading patient data from the database.
/// - `GetQueryExpression` from `SqlScripts` for constructing SQL query expressions.
/// - Data structures `DBPatient`, `DBUser`, and `PatientIdentifierListResultData` for handling internal patient and user data representations.
use crate::{
    CachedFilterManager::CacheFactory::{createFilterManager, getFilterResults, SingletonReader},
    DataAccess::{PatientReader::PatientReader::readPatientTable, SqlScripts::GetQueryExpression},
    InternalData::{patient::DBPatient, Scheme::PatientIdentifierListResultData},
};
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::PatientCore::{Identifier, PatientCore, Sex},
    Repositories::CoreDataRepository::CoreDataRepository,
};

pub(crate) async fn CreatePatientlist(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    transaction: &dyn Client,
) -> anyhow::Result<Vec<DbState<DBPatient>>, WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<PatientCore>> = OnceLock::new();
    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref expression = GetQueryExpression(&options.iter().nth(0).unwrap()).unwrap();
    let filter = options.into_iter().nth(1);

    let patients;

    if filter.is_none() {
        patients = readPatientTable(transaction).await?;
    } else {
        static FILTERED_PATIENT_SQL_HEADER: &'static str = "SELECT DISTINCT * FROM patients\n";

        createFilterManager(&INSTANCE, filter.as_ref().unwrap());
        patients = getFilterResults::<PatientCore, DBPatient>(
            &INSTANCE,
            FILTERED_PATIENT_SQL_HEADER,
            filter.as_ref().unwrap(),
            true,
            transaction,
        )
        .await?;
    }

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
        let mut identifiers = Vec::new();
        let patientIdentifiers = fetchDataAsync::<PatientIdentifierListResultData>(
            expression,
            &[&patient.id],
            transaction,
        )
        .await?;
        for patientIdentifier in patientIdentifiers.iter() {
            identifiers.push(Identifier {
                identifierType: patientIdentifier.identifier_type.as_ref().unwrap().clone(),
                value: Some(patientIdentifier.identifier_value.as_ref().unwrap().clone()),
            });
        }

        patientCore.identifiers = identifiers.clone();
        repository.molgenDbData.push(Box::new(patientCore));
    }

    Ok(patients)
}
