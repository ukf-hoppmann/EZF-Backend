/// Retrieves the row count for a view filtered by process ID, applying optional filters and user group support.
///
/// # Arguments
///
/// * `processes` - A reference to a vector of `DbState<DBProcess>` representing the available processes.
/// * `expressions` - A reference to a vector of `String` containing the query expressions and filter information.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a type implementing the `Client` trait, used for database access.
///
/// # Returns
///
/// Returns `Ok(())` if the row count was successfully calculated and stored in the repository, or an `Err(WeldsError)` if an error occurred (e.g., no rows found).
///
/// # Errors
///
/// Returns an error if:
/// - No correct process ID is found in the query.
/// - No rows are found for the specified table.
/// - Any underlying database or filter operation fails.
///
/// # Details
///
/// - Parses the provided expressions to extract the working user, query expression, and optional filter.
/// - Handles user group support if enabled in the configuration.
/// - Applies filters if specified, using a singleton cache for filter management.
/// - Constructs and executes the appropriate SQL query to retrieve process values.
/// - Counts the number of unique process value IDs, optionally filtering out rows based on blank conditions.
/// - Stores the resulting row count as a string in the provided repository.
///
/// # Example
///
/// ```rust
/// let result = GetViewByProcessIdRowCount(&processes, &expressions, &mut repository, connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::{
        CacheFactory::{
            createFilterManager, createFilteredViewByProcess, getTableFilterResults,
            SingletonReader,
        },
        CREATEDBY_COLUMN, PROCESSID_COLUMN, SELECT_EXTENSION_VIEWTABLE_PART,
        SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART,
    },
    InternalData::{process::DBProcess, Scheme::ProcessValueIdsByProcessIdResultData},
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};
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

    let mut rowCount = 0;
    let sqlExtension;
    let processValues: Vec<DbState<ProcessValueIdsByProcessIdResultData>>;
    let mut blankConditions = Vec::default();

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
        blankConditions.as_mut(),
        connector,
    )
    .await?;

    let foundProcessOption = processes
        .iter()
        .enumerate()
        .find(|s| s.1.id.eq(&processId.to_lowercase()));

    let hashedProcessValues = processValues
        .iter()
        .map(|x| (x.procvalueId.clone(), x.patient_id.clone()))
        .collect::<HashSet<(String, String)>>();

    if !blankConditions.is_empty() {
        if foundProcessOption.is_some() && !processValues.is_empty() {
            let mut formHash = HashMap::default();

            let ref patientIds = hashedProcessValues
                .iter()
                .map(|x| x.1.clone())
                .collect::<Vec<_>>();

            createFilteredViewByProcess(&INSTANCE, processId, patientIds, &mut formHash, connector)
                .await?;

            for hashedIds in hashedProcessValues.iter() {
                if let Some(foundMap) = formHash.iter().find(|(k, _v)| (**k).eq(&hashedIds.0)) {
                    let viewFields = foundMap
                        .1
                        .iter()
                        .map(|(_k, v)| v.clone())
                        .collect::<Vec<_>>();

                    if !blankConditions.is_empty() {
                        let s = viewFields.iter().map(|s| s.fields.clone()).find(|s| {
                            s.iter()
                                .find(|i| {
                                    blankConditions.iter().any(|blanks| {
                                        blanks.0.eq(i.field_id.as_ref().unwrap())
                                            && !i.field_value.is_null()
                                    })
                                })
                                .is_some()
                        });
                        if s.is_some() {
                            continue;
                        }
                        rowCount += 1
                    }
                }
            }
        }
    } else {
        rowCount = hashedProcessValues.len();
    }

    if 0 == rowCount {
        Err(WeldsError::Other(anyhow::anyhow!(
            "No rows found for the specified table"
        )))
    } else {
        let result = rowCount.to_string();
        let resultData = Box::new(ResultData {
            id: Uuid::default(),
            result,
        });

        repository.result = Some(resultData);
        Ok(())
    }
}
