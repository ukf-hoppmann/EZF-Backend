/// Retrieves the row count of process values for a given process ID, applying optional filters and user group support.
///
/// # Parameters
/// - `INSTANCE`: (Only with `support_cache` feature) A reference to a singleton cache reader for `AggregatedPatientCountResultData`.
/// - `expressions`: A vector of strings containing:
///     - The user identifier (index 0).
///     - The SQL count expression (index 1).
///     - An optional filter URI (index 2).
/// - `repository`: A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// - `connector`: A reference to a database client implementing the `Client` trait.
///
/// # Returns
/// Returns `Ok(())` on success, or an `Err(WeldsError)` if an error occurs (e.g., missing process ID, no rows found).
///
/// # Features
/// - If the `support_cache` feature is enabled, uses caching for filter results.
/// - If the `no_cache_support` feature is enabled, uses a static instance for caching.
///
/// # Errors
/// - Returns an error if no valid process ID is found in the filter URI.
/// - Returns an error if no rows are found for the specified table.
///
/// # Side Effects
/// - May reorganize user groups if user group support is enabled.
/// - Updates the provided `repository` with the resulting row count as a string.
///
/// # Async
/// This function is asynchronous and should be awaited.
///
/// # Example
/// ```ignore
/// let result = GetViewProcessValuesByProcessIdRowCount(&INSTANCE, &expressions, &mut repository, &connector).await;
/// ```
use crate::DataAccess::SqlAssets::get_query_expression;
use crate::Filtering::CachedFilterManager::cache_factory::SingletonReader;
use crate::{
    Filtering::CachedFilterManager::cache_factory::{
        create_filter_manager,
        get_cached_data,
        get_table_filter_results,
    },
    InternalData::Scheme::AggregatedPatientCountResultData,
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use Infrastructure::Datasource::QueryType;
use dyn_fmt::AsStrFormatExt;
use function_name::named;
use std::sync::OnceLock;
use anyhow::anyhow;
use uuid::Uuid;
use welds::{ Client, WeldsError };
use Common::{ Database::UriQueryKey, Helper::Functions::to_static_str, Net::getUrlQueryValueByKey };
use Entities::{
    Data::Result::ResultData,
    Repositories::ResultDataRepository::ResultDataRepository,
};

#[named]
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
    let query_name = options
        .get(1)
        .ok_or_else(|| WeldsError::Other(anyhow!("Missing pivot-column query key.")))?;
    let Ok(query_type) = query_name.parse::<QueryType>() else {
        return Err(
            WeldsError::InsertFailed(format!("- missing query expression for {}", query_name))
        );
    };
    let ref sqlCountExpression = get_query_expression(query_type)?;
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
    let cachedData = get_cached_data(&INSTANCE, user, function_name!(), filterUri);
    if let Some(patientCountResult) = cachedData {
        if patientCountResult.is_empty() {
            return Err(
                WeldsError::Other(
                    anyhow::anyhow!("No rows found for the specified table reading from cache")
                )
            );
        } else {
            patientResult = patientCountResult.first().unwrap().totalCount;
        }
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
            #[cfg(feature = "support_cache")] function_name!(),
            sqlQuery,
            runFilters,
            filterUri,
            connector
        ).await?;

        if patientCountResult.is_empty() {
            return Err(
                WeldsError::Other(
                    anyhow::anyhow!("No rows found for the specified table reading from database")
                )
            );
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
