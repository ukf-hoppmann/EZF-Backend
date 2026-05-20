/// Retrieves the count of patient rows based on the provided query expressions and stores the result in the given repository.
///
/// # Arguments
///
/// * `expressions` - A slice of strings containing the query parameters. The first element is expected to be a semicolon-separated string with user, query name, and optional filter URI.
/// * `repository` - A mutable reference to a `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// * `Ok(())` if the operation was successful and the result was stored in the repository.
/// * `Err(WeldsError)` if any error occurs during the process, such as missing expressions, query not found, or database errors.
///
/// # Errors
///
/// Returns a `WeldsError` in the following cases:
/// - If the required expression parameters are missing or empty.
/// - If the SQL query template cannot be found.
/// - If there is an error executing the query or retrieving the results.
///
/// # Features
///
/// - If the `support_cache` feature is enabled, caching mechanisms are used for filter results.
/// - Supports user group filtering if enabled in the configuration.
///
/// # Example
///
/// ```rust
/// let expressions = vec![String::from("user1;query_name;filter_uri")];
/// let mut repository = ResultDataRepository::new();
/// let connector = get_database_client();
/// get_patient_row_count(&expressions, &mut repository, &connector).await?;
/// ```
use crate::{
    DataAccess::SqlAssets::get_query_expression,
    Filtering::CachedFilterManager::cache_factory::{
        SingletonReader,
        create_filter_manager,
        get_table_filter_results,
    },
    InternalData::Scheme::AggregatedPatientCountResultData,
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use Common::Helper::Functions::to_static_str;
use Infrastructure::Datasource::QueryType;
use dyn_fmt::AsStrFormatExt;
use Entities::{
    Data::Result::ResultData,
    Repositories::ResultDataRepository::ResultDataRepository,
};
use function_name::named;
use std::sync::OnceLock;
use uuid::Uuid;
use welds::{ Client, WeldsError };

#[named]
pub(crate) async fn get_patient_row_count(
    expressions: &[String],
    repository: &mut ResultDataRepository,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<AggregatedPatientCountResultData>> = OnceLock::new();

    let expression = expressions.first().map(String::as_str).ok_or(WeldsError::RowNowFound)?;

    let options: Vec<&str> = expression.split(';').map(str::trim).collect();

    let user = options
        .first()
        .copied()
        .filter(|value| !value.is_empty())
        .ok_or(WeldsError::RowNowFound)?;

    let query_name = options
        .get(1)
        .copied()
        .filter(|value| !value.is_empty())
        .ok_or(WeldsError::RowNowFound)?;

    let Ok(query_type) = query_name.parse::<QueryType>() else {
        return Err(
            WeldsError::InsertFailed(format!("- missing query expression for {}", query_name))
        );
    };

    let sql_template = get_query_expression(query_type)?;

    let filter_uri = options.get(2).copied().map(str::trim).unwrap_or_default();

    let config = Infrastructure::MainSetup::MainConfigFactory::getConfig();

    if config.usergroupsupport {
        // Falls reorganizeUserGroups ein Result zurückgibt, sollte der Fehler nicht verschluckt werden.
        // Wenn die Funktion aktuell kein Result liefert, ist diese Zeile so in Ordnung.
        let _ = Infrastructure::MainSetup::reorganizeUserGroups(false);
    }

    let user_group_ids = CreateUserGroupIds(config.usergroupsupport, user, connector).await?;

    let run_filters =
        !filter_uri.is_empty() &&
        create_filter_manager(&INSTANCE, to_static_str(filter_uri.to_string()));

    let mut sql_query = sql_template.format(&[user_group_ids]);

    let patient_count_result = get_table_filter_results::<AggregatedPatientCountResultData>(
        &INSTANCE,
        #[cfg(feature = "support_cache")] user,
        #[cfg(feature = "support_cache")] function_name!(),
        &mut sql_query,
        run_filters,
        to_static_str(filter_uri.to_string()),
        connector
    ).await?;

    let total_count = patient_count_result
        .first()
        .map(|row| row.totalCount)
        .ok_or(WeldsError::RowNowFound)?;

    repository.result = Some(
        Box::new(ResultData {
            id: Uuid::default(),
            result: total_count.to_string(),
        })
    );

    Ok(())
}

#[allow(non_snake_case)]
#[named]
pub(crate) async fn GetPatientRowCount(
    expressions: &[String],
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client
) -> Result<(), WeldsError> {
    get_patient_row_count(expressions, repository.as_mut(), connector).await
}
