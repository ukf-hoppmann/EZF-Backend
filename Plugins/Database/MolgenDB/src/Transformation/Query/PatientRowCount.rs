/// Asynchronously retrieves the patient row count based on the provided filter expressions and user group settings,
/// and stores the result in the given repository.
///
/// # Arguments
///
/// * `expressions` - A slice of strings containing filter and configuration options. The first element is expected to be the user,
///   the second is the SQL template key, and the third (optional) is the filter URI.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a type implementing the `Client` trait, used for database access.
///
/// # Returns
///
/// * `Ok(())` if the operation was successful and the result was stored in the repository.
/// * `Err(WeldsError)` if any error occurs during the process, such as missing expressions, database errors, or no results found.
///
/// # Errors
///
/// Returns a `WeldsError` if:
/// - Required expressions are missing.
/// - The SQL template cannot be retrieved.
/// - No rows are found for the specified table.
/// - Any database or filter operation fails.
///
/// # Side Effects
///
/// - May reorganize user groups if user group support is enabled in the configuration.
/// - Updates the `repository` with the patient count result.
///
/// # Example
///
/// ```ignore
/// let result = GetPatientRowCount(&expressions, &mut repository, connector).await;
/// ```
use dyn_fmt::AsStrFormatExt;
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
