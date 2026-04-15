/// Retrieves the row count of process values for a given process ID, applying optional filters and user group support.
///
/// # Arguments
///
/// * `expressions` - A vector of strings containing query options:
///     - The first element is the user identifier.
///     - The second element is the SQL count expression template.
///     - The third (optional) element is the filter URI.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// * `Ok(())` if the row count was successfully retrieved and stored in the repository.
/// * `Err(WeldsError)` if an error occurs, such as missing process ID, no rows found, or database errors.
///
/// # Errors
///
/// Returns an error if:
/// - The process ID cannot be extracted from the filter URI.
/// - No rows are found for the specified table.
/// - Any database or query execution error occurs.
///
/// # Behavior
///
/// - Optionally reorganizes user groups if user group support is enabled.
/// - Applies filters if a filter URI is provided.
/// - Formats the SQL count expression with the process ID and user group elements.
/// - Executes the query and stores the result in the provided repository.
///
/// # Example
///
/// ```ignore
/// let result = GetViewProcessValuesByProcessIdRowCount(&expressions, &mut repository, &connector).await;
/// ```
use crate::Filtering::CachedFilterManager::cache_factory::SingletonReader;
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::cache_factory::{
        create_filter_manager,
        get_cached_data,
        get_table_filter_results,
    },
    InternalData::Scheme::AggregatedPatientCountResultData,
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use std::sync::OnceLock;
use uuid::Uuid;
use welds::{ Client, WeldsError };
use Common::{ Database::UriQueryKey, Helper::Functions::to_static_str, Net::getUrlQueryValueByKey };
use Entities::{
    Data::Result::ResultData,
    Repositories::ResultDataRepository::ResultDataRepository,
};

pub(crate) async fn GetViewProcessValuesByProcessIdRowCount(
    #[cfg(
        feature = "support_cache"
    )] INSTANCE: &'static OnceLock<SingletonReader<AggregatedPatientCountResultData>>,
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    let mut runFilters = false;
    #[cfg(feature = "no_cache_support")]
    static INSTANCE: OnceLock<SingletonReader<AggregatedPatientCountResultData>> = OnceLock::new();

    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref user = options.get(0).unwrap().to_string();
    let ref sqlCountExpression = GetQueryExpression(options.get(1).unwrap()).unwrap();
    let filter = options.get(2);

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
        runFilters = create_filter_manager(&INSTANCE, filterUri);
    }

    let patientResult;
    let cachedData = get_cached_data(&INSTANCE, user, filterUri);
    if let Some(cache) = cachedData {
        patientResult = cache.len() as i32;
    } else {
        let ref processId = getUrlQueryValueByKey(
            filterUri,
            &UriQueryKey::PId.to_string()
        ).ok_or_else(|| {
            WeldsError::Other(anyhow::anyhow!("No correct process id found in the query."))
        })?;

        let ref mut sqlQuery = sqlCountExpression.format(&[&format!("'{}'", processId), elements]);

        let patientCountResult = get_table_filter_results::<AggregatedPatientCountResultData>(
            &INSTANCE,
            #[cfg(feature = "support_cache")] user,
            sqlQuery,
            runFilters,
            filterUri,
            connector
        ).await?;

        if patientCountResult.is_empty() {
            return Err(WeldsError::Other(anyhow::anyhow!("No rows found for the specified table")));
        } else {
            patientResult = patientCountResult.first().unwrap().totalCount;
        }
    }

    let result = patientResult.to_string();
    let resultData = Box::new(ResultData {
        id: Uuid::default(),
        result,
    });

    repository.result = Some(resultData);
    Ok(())
}
