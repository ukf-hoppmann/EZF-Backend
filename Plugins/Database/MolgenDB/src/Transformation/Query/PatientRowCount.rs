/// Retrieves the patient row count based on the provided query expressions and updates the given repository with the result.
///
/// # Arguments
///
/// * `expressions` - A slice of strings containing the query parameters. The first element is the user identifier,
///   the second is the SQL template, and the third (optional) is the filter URI.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a type implementing the `Client` trait, used for database access.
///
/// # Returns
///
/// * `Ok(())` if the operation was successful and the repository was updated.
/// * `Err(WeldsError)` if any error occurs during the process, such as missing data or database errors.
///
/// # Errors
///
/// Returns `WeldsError::RowNowFound` if required data is missing from the expressions or if no patient count result is found.
/// Propagates any errors encountered during database access or user group creation.
///
/// # Notes
///
/// - Supports optional user group filtering and caching, depending on configuration and feature flags.
/// - Uses a singleton cache for filter results to improve performance when enabled.
/// - The function is asynchronous and should be awaited.
///
/// # Example
///
/// ```rust
/// let result = GetPatientRowCount(&expressions, &mut repository, connector).await;
/// ```
use dyn_fmt::AsStrFormatExt;
use function_name::named;
use std::sync::OnceLock;
use uuid::Uuid;
use welds::{ Client, WeldsError };
use Common::Helper::Functions::to_static_str;
use Entities::{
    Data::Result::ResultData,
    Repositories::ResultDataRepository::ResultDataRepository,
};
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::cache_factory::{
        SingletonReader,
        create_filter_manager,
        get_table_filter_results,
    },
    InternalData::Scheme::AggregatedPatientCountResultData,
    Transformation::Query::UserGroups::CreateUserGroupIds,
};

#[allow(unused)]
#[named]
pub(crate) async fn GetPatientRowCount(
    expressions: &[String],
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<AggregatedPatientCountResultData>> = OnceLock::new();

    let options: Vec<&str> = expressions
        .first()
        .ok_or(WeldsError::RowNowFound)?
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
        create_filter_manager(&INSTANCE, to_static_str((*filter_uri).to_string()))
    };

    let mut sql_query = sql_template.format(&[elements]);

    let patient_count_result = get_table_filter_results::<AggregatedPatientCountResultData>(
        &INSTANCE,
        #[cfg(feature = "support_cache")] user,
        #[cfg(feature = "support_cache")] function_name!(),
        &mut sql_query,
        run_filters,
        to_static_str(filter_uri),
        connector
    ).await?;

    let first = match patient_count_result.first() {
        Some(v) => v,
        None => {
            return Err(WeldsError::RowNowFound);
        }
    };

    repository.result = Some(
        Box::new(ResultData {
            id: Uuid::default(),
            result: first.totalCount.to_string(),
        })
    );

    Ok(())
}
