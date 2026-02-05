/// Retrieves the row count of process values for a given process ID, applying optional filters and user group support.
///
/// # Arguments
///
/// * `expressions` - A vector of strings containing query options:
///     - The first element is the working user.
///     - The second element is the SQL expression template.
///     - The third element (optional) is the filter URI.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// * `Ok(())` if the row count was successfully retrieved and stored in the repository.
/// * `Err(WeldsError)` if an error occurred, such as missing process ID or no rows found.
///
/// # Errors
///
/// Returns an error if:
/// - The process ID cannot be extracted from the filter URI.
/// - No rows are found for the specified table.
/// - Any underlying database or formatting error occurs.
///
/// # Side Effects
///
/// - May reorganize user groups if user group support is enabled.
/// - Updates the provided `repository` with the result data.
///
/// # Example
///
/// ```ignore
/// let result = GetViewProcessValuesByProcessIdRowCount(&expressions, &mut repository, &connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedViewFilterManager::ViewCacheFactory::{
        createFilterManager, getTableFilterResults, SingletonReader,
    },
    InternalData::Scheme::ProcessViewModels::{
        AggregatedPatientCountResultData, AggregatedPivotColumns,
    },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use std::sync::OnceLock;
use uuid::Uuid;
use welds::{Client, WeldsError};
use Common::{
    Database::{MsSqlWorker::fetchDataAsync, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::{
    Data::Result::ResultData, Repositories::ResultDataRepository::ResultDataRepository,
};

pub(crate) async fn GetViewProcessValuesByProcessIdRowCount(
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<AggregatedPatientCountResultData>> = OnceLock::new();
    let mut runFilters = false;
    let mut filterUri = "";

    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref workingUser = options.iter().nth(0).unwrap().to_string();
    let ref sqlPivotColumnsExpression =
        GetQueryExpression(*options.iter().nth(1).as_ref().unwrap()).unwrap();
    let ref sqlCountExpression =
        GetQueryExpression(*options.iter().nth(2).as_ref().unwrap()).unwrap();
    let filter = options.into_iter().nth(3);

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

    let ref processId = getUrlQueryValueByKey(filterUri, &UriQueryKey::PId.to_string())
        .ok_or_else(|| {
            WeldsError::Other(anyhow::anyhow!("No correct process id found in the query."))
        })?;

    let processViewPivotColumns = fetchDataAsync::<AggregatedPivotColumns>(
        sqlPivotColumnsExpression,
        &[processId],
        connector,
    )
    .await?;

    let ref mut pivotColumns = String::default();
    if !processViewPivotColumns.is_empty() {
        *pivotColumns = processViewPivotColumns
            .first()
            .unwrap()
            .pivotColumns
            .clone();
    } else {
        Err(WeldsError::Other(anyhow::anyhow!(
            "No correct pivot columns found for the process view."
        )))?;
    };

    let ref mut sqlQuery =
        sqlCountExpression.format(&[&format!("'{}'", processId), pivotColumns, elements]);

    let patientCountResult = getTableFilterResults::<AggregatedPatientCountResultData>(
        &INSTANCE, sqlQuery, runFilters, filterUri, connector,
    )
    .await?;

    if patientCountResult.is_empty() {
        Err(WeldsError::Other(anyhow::anyhow!(
            "No rows found for the specified table"
        )))
    } else {
        let result = patientCountResult.first().unwrap().totalCount.to_string();
        let resultData = Box::new(ResultData {
            id: Uuid::default(),
            result,
        });

        repository.result = Some(resultData);
        Ok(())
    }
}
