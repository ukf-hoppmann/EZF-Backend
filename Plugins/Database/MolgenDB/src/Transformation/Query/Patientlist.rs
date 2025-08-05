/// Asynchronously creates a patient list based on provided filter expressions and updates the given repository.
///
/// # Arguments
///
/// * `expressions` - A vector of strings containing filter expressions and query options.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where patient core data will be stored.
/// * `transaction` - A reference to a database client used for executing queries.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DbState<DBPatient>` on success, or a `WeldsError` on failure.
///
/// # Behavior
///
/// - If no filter is provided, retrieves all patients from the database.
/// - If a filter is provided, applies the filter and retrieves the filtered patient list.
/// - For each patient, constructs a `PatientCore` object, populates its fields, fetches patient identifiers,
///   and adds it to the repository.
/// - Returns the list of database patient states.
///
/// # Errors
///
/// Returns an error if any database operation or data transformation fails.
///
/// # Example
///
/// ```rust
/// let patients = CreatePatientlist(&expressions, &mut repository, transaction).await?;
/// ```
use crate::{
    CachedFilterManager::CacheFactory::{createFilterManager, getFilterResults, SingletonReader},
    DataAccess::{PatientReader::PatientReader::readPatientTable, SqlScripts::GetQueryExpression},
    InternalData::{patient::DBPatient, Scheme::PatientIdentifierListResultData},
};
use std::sync::OnceLock;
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
