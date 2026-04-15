/// Asynchronously creates a patient list by querying the database with the provided expressions,
/// applying user group and filter logic, and populating the given repository with patient data.
///
/// # Arguments
///
/// * `expressions` - A slice of strings containing query parameters. The first element is expected to be the user,
///   the second is a SQL template, and the third (optional) is a filter URI.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting patient data will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// * `Result<(), WeldsError>` - Returns `Ok(())` if the patient list was successfully created and stored in the repository,
///   or a `WeldsError` if any step fails (e.g., missing data, query failure, or deserialization error).
///
/// # Errors
///
/// Returns `WeldsError::RowNowFound` if required data is missing or cannot be found,
/// or propagates errors from database operations and deserialization.
///
/// # Behavior
///
/// - Retrieves configuration and user group information.
/// - Optionally applies filters based on the provided filter URI.
/// - Executes a SQL query to fetch aggregated patient results.
/// - Deserializes patient data and fetches additional identifiers for each patient.
/// - Populates the repository with enriched patient core data.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::cache_factory::{
        SingletonReader,
        create_filter_manager,
        get_table_filter_results,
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
    expressions: &[String],
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<AggregatedPatientsResultData>> = OnceLock::new();

    let options: Vec<&str> = expressions
        .first()
        .ok_or(WeldsError::RowNowFound)
        ? // safer
        .split(';')
        .collect();

    let user = options.get(0).ok_or(WeldsError::RowNowFound)?;
    let sql_template = GetQueryExpression(
        options.get(1).ok_or(WeldsError::RowNowFound)?
    ).unwrap_or_default();

    let filter_uri = options.get(2).unwrap_or(&"").to_string();

    let config = Infrastructure::MainSetup::MainConfigFactory::getConfig();
    if config.usergroupsupport {
        let _ = Infrastructure::MainSetup::reorganizeUserGroups(false);
    }

    let elements = CreateUserGroupIds(config.usergroupsupport, user, connector).await?;

    let run_filters = if filter_uri.is_empty() {
        false
    } else {
        create_filter_manager(&INSTANCE, to_static_str(filter_uri.clone()))
    };

    let mut sql_query = sql_template.format(&[elements]);

    let patient_result = get_table_filter_results::<AggregatedPatientsResultData>(
        &INSTANCE,
        #[cfg(feature = "support_cache")] user,
        &mut sql_query,
        run_filters,
        to_static_str(filter_uri),
        connector
    ).await?;

    let first = match patient_result.first() {
        Some(v) => v,
        None => {
            return Err(WeldsError::RowNowFound);
        }
    };

    let patients: Vec<SimplePatientRow> = serde_json
        ::from_str(&first.resultJson)
        .map_err(|_| WeldsError::RowNowFound)?;

    let identifier_query = GetQueryExpression(
        &QueryType::QueryPatientIdentifierListResultData.to_string()
    );

    for patient in patients {
        let mut patient_core = PatientCore::default();

        patient_core.id = Some(patient.patient_id.to_string());
        patient_core.first_name = patient.first_name;
        patient_core.last_name = patient.last_name;
        patient_core.primary_hospital_id = patient.primary_hospital_id;
        patient_core.date_of_birth = serde_json::Value::from(patient.date_of_birth);

        patient_core.sex = match patient.sex.as_str() {
            "f" => Sex::Female,
            "m" => Sex::Male,
            _ => Sex::Unknown,
        };

        let identifiers = fetchDataAsync::<PatientIdentifierListResultData>(
            identifier_query.as_ref().unwrap(),
            &[&patient_core.id.as_deref().unwrap_or_default().to_string()],
            connector
        ).await?
            .into_iter()
            .filter_map(|i| {
                Some(Identifier {
                    identifierType: i.identifier_type.as_ref().unwrap().clone(),
                    value: i.identifier_value.clone(),
                })
            })
            .collect::<Vec<_>>();

        if !identifiers.is_empty() {
            patient_core.identifiers = Some(identifiers);
        }

        repository.molgenDbData.push(Box::new(patient_core));
    }

    Ok(())
}
