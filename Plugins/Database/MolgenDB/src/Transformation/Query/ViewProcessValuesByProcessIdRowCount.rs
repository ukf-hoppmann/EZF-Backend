/// Retrieves the row count of process values for the given processes and expressions.
///
/// This asynchronous function processes a list of `DBProcess` states and query expressions,
/// applies optional filtering, and interacts with the provided `ResultDataRepository` and database connector.
/// It supports user group filtering if enabled in the configuration. If no rows are found,
/// it returns a `WeldsError::Other` error.
///
/// # Arguments
///
/// * `processes` - A reference to a vector of `DbState<DBProcess>` representing the processes to query.
/// * `expressions` - A reference to a vector of `String` containing query expressions and options.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` for data access.
/// * `connector` - A reference to a type implementing the `Client` trait for database operations.
///
/// # Returns
///
/// * `anyhow::Result<(), WeldsError>` - Returns `Ok(())` on success, or a `WeldsError` if no rows are found or an error occurs.
///
/// # Errors
///
/// Returns a `WeldsError::Other` if no rows are found for the specified table or if any error occurs during processing.
///
/// # Example
///
/// ```ignore
/// let result = GetViewProcessValuesByProcessIdRowCount(&processes, &expressions, &mut repository, &connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedViewFilterManager::{
        ViewCacheFactory::{createFilterManager, getTableFilterResults, SingletonReader},
        CREATEDBY_COLUMN, PROCESSID_COLUMN, PROCESSVALUEVIEW_WHERECLAUSE_BEGIN,
        SELECT_PROCESS_VALUE_VIEW,
    },
    InternalData::{process::DBProcess, Scheme::ProcessViewModels::ProcessValueViewResultData},
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use std::sync::OnceLock;
use welds::{state::DbState, Client, WeldsError};
use Common::{Database::UriQueryKey, Helper::Functions::to_static_str, Net::getUrlQueryValueByKey};
use Entities::Repositories::ResultDataRepository::ResultDataRepository;

pub(crate) async fn GetViewProcessValuesByProcessIdRowCount(
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<ProcessValueViewResultData>> = OnceLock::new();
    let mut runFilters = false;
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
        runFilters = createFilterManager(&INSTANCE, filterUri);
    }

    let ref filter = getUrlQueryValueByKey(filterUri, &UriQueryKey::Filter.to_string());
    let ref processId = getUrlQueryValueByKey(filterUri, &UriQueryKey::PId.to_string())
        .ok_or_else(|| {
            WeldsError::Other(anyhow::anyhow!("No correct process id found in the query."))
        })?;

    let mut rowCount = 0;

    let ref whereClause = PROCESSVALUEVIEW_WHERECLAUSE_BEGIN.format(&[
        PROCESSID_COLUMN,
        &format!("'{}'", processId),
        CREATEDBY_COLUMN,
        elements,
    ]);

    let ref mut sqlQuery = format!("{} {}", SELECT_PROCESS_VALUE_VIEW, whereClause);

    let processValues = getTableFilterResults::<ProcessValueViewResultData>(
        &INSTANCE, sqlQuery, filterUri, connector,
    )
    .await?;

    Err(WeldsError::Other(anyhow::anyhow!(
        "No rows found for the specified table"
    )))
}
