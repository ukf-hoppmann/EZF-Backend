use std::sync::OnceLock;

/// Asynchronously retrieves the row count for a specified table using a query expression.
///
/// # Arguments
///
/// * `expressions` - A vector of strings containing query options. The first element should contain the query expression and table name separated by a semicolon.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DbState<TableRowCountResultData>` on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if the table name is missing or invalid, or if the query execution fails.
///
/// # Example
///
/// ```rust
/// let expressions = vec!["query_expression;table_name".to_string()];
/// let mut repository = Box::new(ResultDataRepository::new());
/// let result = GetTableRowCount(&expressions, &mut repository, &connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::{
        CacheFactory::{createFilterManager, getTableFilterResults, SingletonReader},
        CREATEDBY_COLUMN, SELECT_EXTENSION_TABLE_PART, SELECT_TABLE_PART, SELECT_WITH_TABLE_PART,
    },
    InternalData::Scheme::TableRowCountResultData,
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use uuid::Uuid;
use welds::{state::DbState, Client, WeldsError};
use Common::{Database::UriQueryKey, Helper::Functions::to_static_str, Net::getUrlQueryValueByKey};
use Entities::{
    Data::Result::ResultData, Repositories::ResultDataRepository::ResultDataRepository,
};

pub(crate) async fn GetTableRowCount(
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<Vec<DbState<TableRowCountResultData>>, WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<ResultData>> = OnceLock::new();
    let mut runFilters = false;
    let mut filterUri = "";

    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref workingUser = options.iter().nth(0).unwrap().to_string();
    let expressionEnvelope =
        Some(GetQueryExpression(options.iter().nth(1).as_ref().unwrap()).unwrap());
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

    if runFilters {
        let tablename =
            getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string()).unwrap_or_default();
        let sqlTablePart = SELECT_TABLE_PART.format(&[&tablename, CREATEDBY_COLUMN, elements]);
        let sqlSelectionHeader = SELECT_WITH_TABLE_PART.format(&[&sqlTablePart]);
        let sqlExtension = SELECT_EXTENSION_TABLE_PART.to_string();

        let tableRowCount = getTableFilterResults::<ResultData, TableRowCountResultData>(
            &INSTANCE,
            expressionEnvelope.as_ref(),
            &sqlSelectionHeader,
            &sqlExtension,
            filterUri,
            connector,
        )
        .await?;

        if tableRowCount.is_empty() {
            return Err(WeldsError::Other(anyhow::anyhow!(
                "No rows found for the specified table"
            )));
        }

        let result = tableRowCount.first().as_ref().unwrap().counter.to_string();
        let resultData = Box::new(ResultData {
            id: Uuid::default(),
            result,
        });

        repository.result = Some(resultData);
        return Ok(tableRowCount);
    }

    Err(WeldsError::Other(anyhow::anyhow!(
        "Invalid filter: {:?}",
        filter
    )))
}
