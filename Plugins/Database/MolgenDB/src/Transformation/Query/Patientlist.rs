/// Asynchronously creates a patient list based on provided filter expressions and user context.
///
/// # Arguments
///
/// * `expressions` - A vector of strings containing filter expressions and user information.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where patient data will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DbState<DBPatient>` on success, or a `WeldsError` on failure.
///
/// # Details
///
/// - Parses the `expressions` vector to extract the working user, query expression, and optional filter.
/// - Handles user group support and reorganizes user groups if enabled in the configuration.
/// - Creates user group IDs for filtering if user group support is enabled.
/// - If a filter is provided, initializes a filter manager and determines the table name for the query.
/// - Constructs SQL query parts dynamically based on the table name and user group elements.
/// - Retrieves filtered patient results from the database.
/// - For each patient, constructs a `PatientCore` object, populates its fields, and fetches associated identifiers.
/// - Populates the provided repository with the constructed patient data.
/// - Returns the list of patients retrieved from the database.
///
/// # Errors
///
/// Returns an error if any database operation fails or if required data is missing in the expressions vector.
///
/// # Example
///
/// ```ignore
/// let patients = CreatePatientlist(&expressions, &mut repository, connector).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::ViewCacheFactory::{
        SingletonReader,
        createFilterManager,
        getTableFilterResults,
    },
    InternalData::Scheme::{
        AggregatedPatientsResultData,
        PatientIdentifierListResultData,
        PatientViewModel::SimplePatientRow,
    },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use Infrastructure::Datasource::QueryType;
use dyn_fmt::AsStrFormatExt;
use std::sync::OnceLock;
use welds::{ Client, WeldsError };
use Common::{ Database::MsSqlWorker::fetchDataAsync, Helper::Functions::to_static_str };
use Entities::{
    Data::PatientCore::{ Identifier, PatientCore, Sex },
    Repositories::CoreDataRepository::CoreDataRepository,
};

pub(crate) async fn CreatePatientlist(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<AggregatedPatientsResultData>> = OnceLock::new();
    let mut runFilters = false;
    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref user = options.iter().nth(0).unwrap().to_string();
    let ref sqlTableExpression = GetQueryExpression(
        *options.iter().nth(1).as_ref().unwrap()
    ).unwrap();
    let filter = options.into_iter().nth(2);

    let usergroupSupport =
        Infrastructure::MainSetup::MainConfigFactory::getConfig().usergroupsupport;

    if usergroupSupport {
        let _ = Infrastructure::MainSetup::reorganizeUserGroups(false);
    }
    let ref elements = CreateUserGroupIds(usergroupSupport, user, connector).await?;

    let filterUri = match filter {
        Some(uri) => to_static_str(uri.to_string()),
        None => "",
    };

    if !filterUri.is_empty() {
        runFilters = createFilterManager(&INSTANCE, filterUri);
    }

    let ref mut sqlQuery = sqlTableExpression.format(&[elements]);

    let patientResult = getTableFilterResults::<AggregatedPatientsResultData>(
        &INSTANCE,
        user,
        sqlQuery,
        runFilters,
        filterUri,
        connector
    ).await?;

    if !patientResult.is_empty() {
        let patientsResult = serde_json::from_str::<Vec<SimplePatientRow>>(
            &patientResult.first().as_ref().unwrap().resultJson
        );
        if let Ok(patients) = patientsResult.as_ref() {
            for patient in patients.iter() {
                let mut patientCore = PatientCore::default();
                patientCore.id = Some(patient.patient_id.to_string());
                patientCore.first_name = patient.first_name.clone();
                patientCore.last_name = patient.last_name.clone();
                patientCore.primary_hospital_id = patient.primary_hospital_id.clone();
                patientCore.date_of_birth = serde_json::Value::from(patient.date_of_birth.clone());
                match patient.sex.as_str() {
                    "f" => {
                        patientCore.sex = Sex::Female;
                    }
                    "m" => {
                        patientCore.sex = Sex::Male;
                    }
                    _ => {
                        patientCore.sex = Sex::Unknown;
                    }
                }
                let mut identifiers = Vec::new();
                let ref expression = GetQueryExpression(
                    &QueryType::QueryPatientIdentifierListResultData.to_string()
                ).unwrap();
                let patientIdentifiers = fetchDataAsync::<PatientIdentifierListResultData>(
                    expression,
                    &[patientCore.id.as_ref().unwrap()], // is patient id
                    connector
                ).await?;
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

            return Ok(());
        }
    }

    Err(WeldsError::RowNowFound)
}
