/// Creates a patient list by processing the given expressions, loading patient data,
/// resolving user group IDs, applying filters, and mapping results into the repository.
///
/// # Arguments
///
/// * `expressions` - A slice of strings containing the user, query name, and filter URI.
/// * `repository` - A mutable reference to the core data repository where results are stored.
/// * `connector` - A reference to the database client.
///
/// # Returns
///
/// Returns `Ok(())` if the patient list was successfully created and stored in the repository,
/// or a `WeldsError` if any step fails (e.g., missing data, query errors).
///
/// # Errors
///
/// Returns an error if:
/// - The expressions are missing or malformed.
/// - The query template cannot be found.
/// - No patients are found.
/// - There is a failure in loading identifiers or mapping data.
///
/// # Features
///
/// If the `support_cache` feature is enabled, caching is used for filter results.
///
/// # Example
///
/// ```ignore
/// let result = CreatePatientlist(&expressions, &mut repository, &connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::{
        raw_cache_factory::{
            create_filter_manager,
            get_table_filter_raw_results,
            SingletonRawReader,
        },
    },
    InternalData::Scheme::{ PatientIdentifierListResultData, PatientViewModel::SimplePatientRow },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use anyhow::anyhow;
use Common::{ Database::MsSqlWorker::fetchDataAsync, Helper::Functions::to_static_str };
use dyn_fmt::AsStrFormatExt;
use Entities::{
    Data::PatientCore::{ Identifier, PatientCore, Sex },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use function_name::named;
use Infrastructure::Datasource::QueryType;
use std::{ collections::{ BTreeMap, BTreeSet }, sync::OnceLock };
use welds::{ Client, WeldsError };

type IdentifierMap = BTreeMap<String, Vec<Identifier>>;

#[derive(Debug)]
struct PatientListRequest {
    user: String,
    sql_template: String,
    filter_uri: String,
}

#[named]
pub(crate) async fn create_patient_list(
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

    if patients.is_empty() {
        return Err(WeldsError::RowNowFound);
    }

    let identifier_map = load_identifiers_batch(&patients, connector).await?;

    repository.molgenDbData.extend(
        patients
            .into_iter()
            .map(|patient| {
                Box::new(map_patient_core(patient, &identifier_map)) as Box<
                    dyn Entities::Interfaces::IData::IData
                >
            })
    );

    Ok(())
}

fn parse_patient_list_request(expressions: &[String]) -> Result<PatientListRequest, WeldsError> {
    let raw = expressions.first().map(String::as_str).ok_or(WeldsError::RowNowFound)?;

    let options: Vec<&str> = raw.split(';').map(str::trim).collect();

    let user = options
        .first()
        .copied()
        .filter(|value| !value.is_empty())
        .ok_or(WeldsError::RowNowFound)?
        .to_string();

    let query_name = options
        .get(1)
        .copied()
        .filter(|value| !value.is_empty())
        .ok_or(WeldsError::RowNowFound)?;

    let sql_template = GetQueryExpression(query_name)
        .ok_or_else(|| {
            WeldsError::Other(anyhow!("Query expression '{}' not found.", query_name))
        })?
        .to_string();

    let filter_uri = options.get(2).copied().unwrap_or_default().to_string();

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
    let filter_uri = request.filter_uri.as_str();

    let run_filters =
        !filter_uri.is_empty() &&
        create_filter_manager(instance, to_static_str(filter_uri.to_string()));

    let mut sql_query = request.sql_template.format(&[user_group_ids]);

    get_table_filter_raw_results::<SimplePatientRow>(
        instance,
        #[cfg(feature = "support_cache")] &request.user,
        #[cfg(feature = "support_cache")] function_name,
        &mut sql_query,
        run_filters,
        to_static_str(filter_uri.to_string()),
        connector
    ).await
}

async fn load_identifiers_batch(
    patients: &[SimplePatientRow],
    connector: &dyn Client
) -> Result<IdentifierMap, WeldsError> {
    let patient_ids: BTreeSet<String> = patients
        .iter()
        .map(|patient| patient.patient_id.to_string())
        .collect();

    if patient_ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let sql_identifier_template = GetQueryExpression(
        &QueryType::QueryPatientIdentifierListResultData.to_string()
    ).ok_or_else(|| {
        WeldsError::Other(
            anyhow!("Query expression for batch patient identifier loading not found.")
        )
    })?;

    let joined_ids = patient_ids
        .iter()
        .map(|id| quote_sql_string(id))
        .collect::<Vec<_>>()
        .join(",");

    let query = sql_identifier_template.format(&[&joined_ids]);

    let rows = fetchDataAsync::<PatientIdentifierListResultData>(&query, &[], connector).await?;

    let mut identifier_map: IdentifierMap = BTreeMap::new();

    for row in rows {
        let Some(patient_id) = row.id.clone() else {
            continue;
        };

        let Some(identifier_type) = row.identifier_type.clone() else {
            continue;
        };

        identifier_map.entry(patient_id).or_default().push(Identifier {
            identifierType: identifier_type,
            value: row.identifier_value.clone(),
        });
    }

    Ok(identifier_map)
}

fn map_patient_core(patient: SimplePatientRow, identifier_map: &IdentifierMap) -> PatientCore {
    let patient_id = patient.patient_id.to_string();

    let identifiers = identifier_map
        .get(&patient_id)
        .filter(|identifiers| !identifiers.is_empty())
        .cloned();

    PatientCore {
        id: Some(patient_id),
        first_name: patient.first_name,
        last_name: patient.last_name,
        primary_hospital_id: patient.primary_hospital_id,
        date_of_birth: serde_json::Value::from(patient.date_of_birth),
        sex: map_sex(&patient.sex),
        identifiers,
        ..PatientCore::default()
    }
}

fn map_sex(value: &str) -> Sex {
    match value.trim().to_lowercase().as_str() {
        "f" | "female" | "weiblich" => Sex::Female,
        "m" | "male" | "männlich" | "maennlich" => Sex::Male,
        _ => Sex::Unknown,
    }
}

fn quote_sql_string(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

#[allow(non_snake_case)]
#[named]
pub(crate) async fn CreatePatientlist(
    expressions: &[String],
    repository: &mut CoreDataRepository,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    create_patient_list(expressions, repository, connector).await
}
