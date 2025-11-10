/// Retrieves the row count for a view filtered by a specific process ID.
///
/// This asynchronous function constructs and executes a query to count the number of rows
/// in a view table associated with a given process ID, optionally applying additional filters.
/// It supports user group filtering and caching of filter results. The result is stored in the
/// provided `ResultDataRepository`.
///
/// # Arguments
///
/// * `processes` - A reference to a vector of `DbState<DBProcess>` representing the available processes.
/// * `expressions` - A reference to a vector of strings containing query expressions and options.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns `Ok(())` if the row count was successfully retrieved and stored in the repository,
/// or a `WeldsError` wrapped in `anyhow::Result` if an error occurred (e.g., no rows found,
/// missing process ID, or query execution failure).
///
/// # Errors
///
/// Returns an error if:
/// - The process ID is not found in the query.
/// - No rows are found for the specified table.
/// - The process ID does not match any in the provided processes.
/// - Any database or query execution error occurs.
///
/// # Example
///
/// ```ignore
/// let result = GetViewByProcessIdRowCount(&processes, &expressions, &mut repository, connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::{
        CacheFactory::{createFilterManager, getTableFilterResults, SingletonReader},
        CREATEDBY_COLUMN, PROCESSID_COLUMN, SELECT_EXTENSION_VIEWTABLE_PART,
        SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART,
    },
    InternalData::{process::DBProcess, Scheme::ProcessValueIdsByProcessIdResultData},
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use std::sync::OnceLock;
use uuid::Uuid;
use welds::{state::DbState, Client, WeldsError};
use Common::{Database::UriQueryKey, Helper::Functions::to_static_str, Net::getUrlQueryValueByKey};
use Entities::{
    Data::Result::ResultData, Repositories::ResultDataRepository::ResultDataRepository,
};

pub(crate) async fn GetViewByProcessIdRowCount(
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<ResultData>> = OnceLock::new();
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

    let sqlExtension;
    let processValues;
    let sqlSelectionHeader = expression.format(&[elements]);
    if filter.is_none() || !runFilters {
        sqlExtension = SELECT_EXTENSION_VIEWTABLE_PART.format(&[
            PROCESSID_COLUMN,
            &format!("'{}'", processId),
            CREATEDBY_COLUMN,
            elements,
        ]);
    } else {
        sqlExtension = SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART.format(&[
            PROCESSID_COLUMN,
            &format!("'{}'", processId),
            CREATEDBY_COLUMN,
            elements,
        ]);
    }

    processValues = getTableFilterResults::<ResultData, ProcessValueIdsByProcessIdResultData>(
        &INSTANCE,
        None,
        &sqlSelectionHeader,
        &sqlExtension,
        filterUri,
        connector,
    )
    .await?;

    if processValues.is_empty() {
        return Err(WeldsError::Other(anyhow::anyhow!(
            "No rows found for the specified table"
        )));
    }

    let foundProcessOption = processes
        .iter()
        .enumerate()
        .find(|s| s.1.id.eq(&processId.to_lowercase()));

    if foundProcessOption.is_some() {
        let result = processValues.len().to_string();
        let resultData = Box::new(ResultData {
            id: Uuid::default(),
            result,
        });

        repository.result = Some(resultData);
        return Ok(());
    }

    Err(WeldsError::RowNowFound)
}
