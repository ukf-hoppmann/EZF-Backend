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
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::{
        CacheFactory::{createFilterManager, getTableFilterResults, SingletonReader},
        CREATEDBY_COLUMN, PATIENTS_TABLENAME, SELECT_EXTENSION_TABLE_PART, SELECT_TABLE_PART,
        SELECT_WITH_TABLE_PART,
    },
    InternalData::{patient::DBPatient, Scheme::PatientIdentifierListResultData},
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use std::sync::OnceLock;
use welds::{state::DbState, Client, WeldsError};
use Common::{
    Database::{MsSqlWorker::fetchDataAsync, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::{
    Data::PatientCore::{Identifier, PatientCore, Sex},
    Repositories::CoreDataRepository::CoreDataRepository,
};

pub(crate) async fn CreatePatientlist(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<Vec<DbState<DBPatient>>, WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<PatientCore>> = OnceLock::new();
    let mut filterUri = "";

    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref workingUser = options.iter().nth(0).unwrap().to_string();
    let ref expression = GetQueryExpression(*options.iter().nth(1).as_ref().unwrap()).unwrap();
    let filter = options.into_iter().nth(2);

    let usergroupSupport =
        Infrastructure::MainSetup::MainConfigFactory::getConfig().usergroupsupport;

    if usergroupSupport {
        let _ = Infrastructure::MainSetup::reorganizeUserGroups(false);
    }
    let ref elements = CreateUserGroupIds(usergroupSupport, workingUser, connector).await?;

    if filter.is_some() {
        filterUri = to_static_str(filter.as_ref().unwrap().to_string());
        let _ = createFilterManager(&INSTANCE, filterUri);
    }

    let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string())
        .unwrap_or(PATIENTS_TABLENAME.to_string());
    let sqlTablePart = SELECT_TABLE_PART.format(&[&tablename, CREATEDBY_COLUMN, elements]);
    let sqlSelectionHeader = SELECT_WITH_TABLE_PART.format(&[&sqlTablePart]);
    let sqlExtension = SELECT_EXTENSION_TABLE_PART.to_string();

    let patients = getTableFilterResults::<PatientCore, DBPatient>(
        &INSTANCE,
        None,
        &sqlSelectionHeader,
        &sqlExtension,
        filterUri,
        connector,
    )
    .await?;

    for patient in patients.iter() {
        let mut patientCore = PatientCore::default();
        patientCore.id = Some(patient.id.clone());
        patientCore.first_name = patient.first_name.as_ref().unwrap().clone();
        patientCore.last_name = patient.last_name.as_ref().unwrap().clone();
        patientCore.primary_hospital_id = patient.primary_hospital_id.as_ref().unwrap().clone();
        if patient.date_of_birth.is_some() {
            patientCore.date_of_birth =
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
            connector,
        )
        .await?;
        for patientIdentifier in patientIdentifiers.iter() {
            identifiers.push(Identifier {
                identifierType: patientIdentifier.identifier_type.as_ref().unwrap().clone(),
                value: Some(patientIdentifier.identifier_value.as_ref().unwrap().clone()),
            });
        }

        if !identifiers.is_empty() {
            patientCore.identifiers = Some(identifiers.clone());
        }
        repository.molgenDbData.push(Box::new(patientCore));
    }

    Ok(patients)
}
