/// Asynchronously retrieves the row count for a specified table, applying optional filters and user group restrictions.
///
/// # Arguments
///
/// * `expressions` - A vector of strings containing query parameters:
///     - The first element is the working user identifier.
///     - The second element is the query expression envelope.
///     - The third element (optional) is the filter URI.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// * `Ok(())` if the row count was successfully retrieved and stored in the repository.
/// * `Err(WeldsError)` if an error occurs, such as missing rows or invalid filters.
///
/// # Errors
///
/// Returns an error if:
/// - No rows are found for the specified table.
/// - The filter is invalid or missing.
/// - Any underlying database or infrastructure error occurs.
///
/// # Example
///
/// ```rust,ignore
/// let result = GetTableRowCount(&expressions, &mut repository, &connector).await;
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
    Filtering::CachedFilterManager::ViewCacheFactory::{
        SingletonReader,
        createFilterManager,
        getTableFilterResults,
    },
    InternalData::Scheme::AggregatedPatientCountResultData,
    Transformation::Query::UserGroups::CreateUserGroupIds,
};

pub(crate) async fn GetPatientRowCount(
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<AggregatedPatientCountResultData>> = OnceLock::new();
    let mut runFilters = false;

    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref user = options.iter().nth(0).unwrap().to_string();
    let ref sqlCountExpression = GetQueryExpression(
        *options.iter().nth(1).as_ref().unwrap()
    ).unwrap();
    let filter = options.into_iter().nth(2);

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
        runFilters = createFilterManager(&INSTANCE, filterUri);
    }

    let ref mut sqlQuery = sqlCountExpression.format(&[elements]);

    let patientCountResult = getTableFilterResults::<AggregatedPatientCountResultData>(
        &INSTANCE,
        user,
        sqlQuery,
        runFilters,
        filterUri,
        connector
    ).await?;

    if patientCountResult.is_empty() {
        Err(WeldsError::Other(anyhow::anyhow!("No rows found for the specified table")))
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
