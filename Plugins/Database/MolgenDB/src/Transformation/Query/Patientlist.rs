/// Creates a patient list by executing a SQL query with optional filters and user group support,
/// then loads patient identifiers and maps the results into the repository.
///
/// # Arguments
///
/// * `expressions` - A slice of strings containing the user, SQL template, and filter URI.
/// * `repository` - A mutable reference to the core data repository where patient data will be stored.
/// * `connector` - A reference to the database client for executing queries.
///
/// # Returns
///
/// * `Result<(), WeldsError>` - Returns `Ok(())` if successful, or a `WeldsError` if an error occurs.
///
/// # Workflow
///
/// 1. Parses the request from the provided expressions.
/// 2. Resolves user group IDs if user group support is enabled.
/// 3. Loads patients using the SQL template and optional filters.
/// 4. Loads patient identifiers in batch for the retrieved patients.
/// 5. Maps each patient row to a `PatientCore` object and pushes it to the repository.
///
/// # Errors
///
/// Returns `WeldsError::RowNowFound` if no patients are found or if required data is missing.
/// Returns other `WeldsError` variants for query or mapping failures.
///
/// # Example
///
/// ```ignore
/// let result = CreatePatientlist(&expressions, &mut repository, connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::{
        raw_cache_factory::{ create_filter_manager, get_table_filter_raw_results },
        raw_cache_factory::SingletonRawReader,
    },
    InternalData::Scheme::{ PatientIdentifierListResultData, PatientViewModel::SimplePatientRow },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use anyhow::anyhow;
use dyn_fmt::AsStrFormatExt;
use function_name::named;
use std::collections::{ BTreeMap, BTreeSet };
use std::sync::OnceLock;
use welds::{ Client, WeldsError };
use Common::{ Database::MsSqlWorker::fetchDataAsync, Helper::Functions::to_static_str };
use Entities::{
    Data::PatientCore::{ Identifier, PatientCore, Sex },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

type IdentifierMap = BTreeMap<String, Vec<Identifier>>;

#[derive(Debug)]
struct PatientListRequest {
    user: String,
    sql_template: String,
    filter_uri: String,
}

#[named]
pub(crate) async fn CreatePatientlist(
    expressions: &[String],
    repository: &mut CoreDataRepository,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonRawReader<SimplePatientRow>> = OnceLock::new();

    let request = parse_patient_list_request(expressions)?;
    let user_group_ids = resolve_user_group_ids(&request.user, connector).await?;

    let patients = load_patients(
        &INSTANCE,
        &request,
        &user_group_ids,
        #[cfg(feature = "support_cache")] function_name!(),
        connector
    ).await?;

    let mut result = Err(WeldsError::RowNowFound);
    if !patients.is_empty() {
        let identifier_map = load_identifiers_batch(&patients, connector).await?;

        for patient in patients {
            let patient_core = map_patient_core(patient, &identifier_map);
            repository.molgenDbData.push(Box::new(patient_core));
        }

        result = Ok(());
    }

    result
}

fn parse_patient_list_request(expressions: &[String]) -> Result<PatientListRequest, WeldsError> {
    let raw = expressions.first().ok_or(WeldsError::ActionCanceled)?;
    let options: Vec<&str> = raw.split(';').collect();

    let user = options.first().ok_or(WeldsError::ActionCanceled)?.to_string();

    let sql_template = GetQueryExpression(options.get(1).ok_or(WeldsError::ActionCanceled)?)
        .ok_or(WeldsError::ActionCanceled)?
        .to_string();

    let filter_uri = options.get(2).copied().unwrap_or("").to_string();

    Ok(PatientListRequest {
        user,
        sql_template,
        filter_uri,
    })
}

async fn resolve_user_group_ids(user: &str, connector: &dyn Client) -> Result<String, WeldsError> {
    let config = Infrastructure::MainSetup::MainConfigFactory::getConfig();

    if config.usergroupsupport {
        let _ = Infrastructure::MainSetup::reorganizeUserGroups(false);
    }

    CreateUserGroupIds(config.usergroupsupport, user, connector).await
}

async fn load_patients(
    instance: &'static OnceLock<SingletonRawReader<SimplePatientRow>>,
    request: &PatientListRequest,
    user_group_ids: &str,
    #[cfg(feature = "support_cache")] function_name: &str,
    connector: &dyn Client
) -> Result<Vec<SimplePatientRow>, WeldsError> {
    let run_filters = if request.filter_uri.is_empty() {
        false
    } else {
        create_filter_manager(instance, to_static_str(request.filter_uri.clone()))
    };

    let mut sql_query = request.sql_template.format(&[user_group_ids]);

    get_table_filter_raw_results::<SimplePatientRow>(
        instance,
        #[cfg(feature = "support_cache")] &request.user,
        #[cfg(feature = "support_cache")] function_name,
        &mut sql_query,
        run_filters,
        to_static_str(request.filter_uri.clone()),
        connector
    ).await
}

async fn load_identifiers_batch(
    patients: &[SimplePatientRow],
    connector: &dyn Client
) -> Result<IdentifierMap, WeldsError> {
    let patient_ids: BTreeSet<String> = patients
        .iter()
        .map(|p| p.patient_id.to_string())
        .collect();

    if patient_ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let sql_identifier_query = GetQueryExpression(
        &QueryType::QueryPatientIdentifierListResultData.to_string()
    ).ok_or_else(|| {
        WeldsError::Other(
            anyhow!("Query expression for batch patient identifier loading not found.")
        )
    })?;

    let joined_ids = patient_ids
        .iter()
        .map(|x| format!("'{}'", x.to_string()))
        .collect::<Vec<_>>()
        .join(",");

    let query = sql_identifier_query.format(&[&joined_ids]);
    let rows = fetchDataAsync::<PatientIdentifierListResultData>(
        &query,
        &[&joined_ids],
        connector
    ).await?;

    let mut map: IdentifierMap = BTreeMap::new();

    for row in rows {
        let patient_id = match row.id.as_ref() {
            Some(v) => v,
            None => {
                continue;
            }
        };

        let identifier_type = match row.identifier_type.as_ref() {
            Some(v) => v,
            None => {
                continue;
            }
        };

        map.entry(patient_id.clone()).or_default().push(Identifier {
            identifierType: identifier_type.clone(),
            value: row.identifier_value.clone(),
        });
    }

    Ok(map)
}

fn map_patient_core(patient: SimplePatientRow, identifier_map: &IdentifierMap) -> PatientCore {
    let patient_id = patient.patient_id.to_string();

    let mut patient_core = PatientCore {
        id: Some(patient_id.clone()),
        first_name: patient.first_name,
        last_name: patient.last_name,
        primary_hospital_id: patient.primary_hospital_id,
        date_of_birth: serde_json::Value::from(patient.date_of_birth),
        sex: map_sex(&patient.sex),
        ..Default::default()
    };

    if let Some(identifiers) = identifier_map.get(&patient_id) {
        if !identifiers.is_empty() {
            patient_core.identifiers = Some(identifiers.clone());
        }
    }

    patient_core
}

fn map_sex(value: &str) -> Sex {
    match value {
        "f" => Sex::Female,
        "m" => Sex::Male,
        _ => Sex::Unknown,
    }
}
