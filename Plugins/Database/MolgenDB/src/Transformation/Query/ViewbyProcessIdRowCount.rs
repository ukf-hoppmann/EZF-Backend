/// Asynchronously retrieves the row count of patients associated with a specific process ID,
/// applying optional filters and user group support.
///
/// # Arguments
/// * `processes` - A reference to a vector of `DbState<DBProcess>` representing available processes.
/// * `expressions` - A reference to a vector of strings containing query expressions and filter information.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
/// * `Ok(())` if the row count was successfully retrieved and stored in the repository.
/// * `Err(WeldsError)` if no rows are found, the process ID is missing, or any other error occurs.
///
/// # Errors
/// Returns `WeldsError::Other` if no correct process ID is found in the query or if no rows are found for the specified table.
/// Returns `WeldsError::RowNowFound` if the process is not found or no matching data exists.
///
/// # Behavior
/// - Parses query expressions to extract user, filter, and process information.
/// - Supports user group reorganization if enabled in configuration.
/// - Applies filters if provided, using a singleton filter manager.
/// - Fetches process values and patient data, applying filters as needed.
/// - Stores the resulting row count as a string in the repository's result field.
///
/// # Dependencies
/// Relies on various modules for data access, filtering, and entity management.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::{
        CacheFactory::{createFilterManager, getTableFilterResults, SingletonReader},
        CREATEDBY_COLUMN, ID_COLUMN, PATIENTS_TABLENAME, PROCESSID_COLUMN,
    },
    InternalData::{
        patient::DBPatient, process::DBProcess, Scheme::ProcessValueIdsByProcessIdResultData,
    },
    Transformation::Query::{UriFilterTableKey, UserGroups::CreateUserGroupIds, SELECT_TABLE_PART},
};
use dyn_fmt::AsStrFormatExt;
use std::sync::OnceLock;
use uuid::Uuid;
use welds::{state::DbState, Client, WeldsError};
use Common::{
    Database::{MsSqlWorker::fetchDataAsync, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::{
    Data::{ProcessCore::Process, Result::ResultData},
    Repositories::ResultDataRepository::ResultDataRepository,
};

pub(crate) async fn GetViewByProcessIdRowCount(
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<Process>> = OnceLock::new();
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

    let ref processId = getUrlQueryValueByKey(filterUri, &UriQueryKey::PId.to_string())
        .ok_or_else(|| {
            WeldsError::Other(anyhow::anyhow!("No correct process id found in the query."))
        })?;

    let sqlSelectionHeader = expression.format(&[
        elements,
        PROCESSID_COLUMN,
        &format!("'{}'", processId),
        CREATEDBY_COLUMN,
        elements,
    ]);

    let processValues;
    if !runFilters {
        processValues = fetchDataAsync::<ProcessValueIdsByProcessIdResultData>(
            &sqlSelectionHeader,
            &[],
            connector,
        )
        .await?;
    } else {
        processValues = getTableFilterResults::<Process, ProcessValueIdsByProcessIdResultData>(
            &INSTANCE,
            None,
            &sqlSelectionHeader,
            filterUri,
            None,
            connector,
        )
        .await?;
    }

    let foundProcessOption = processes
        .iter()
        .enumerate()
        .find(|s| s.1.id.eq(&processId.to_lowercase()));

    if foundProcessOption.is_some() && !processValues.is_empty() {
        let patientIds = processValues
            .iter()
            .map(|x| format!("'{}'", x.patient_id))
            .collect::<Vec<_>>()
            .join(",");

        let patients;
        let sqlSelectionHeader =
            SELECT_TABLE_PART.format(&[PATIENTS_TABLENAME, ID_COLUMN, &patientIds]);

        if !runFilters {
            patients = fetchDataAsync::<DBPatient>(&sqlSelectionHeader, &[], connector).await?;
        } else {
            let excludes = Some(vec![UriFilterTableKey::STARTROW, UriFilterTableKey::ENDROW]);
            patients = getTableFilterResults::<Process, DBPatient>(
                &INSTANCE,
                None,
                &sqlSelectionHeader,
                filterUri,
                excludes,
                connector,
            )
            .await?;
        }

        if patients.is_empty() {
            return Err(WeldsError::Other(anyhow::anyhow!(
                "No rows found for the specified table"
            )));
        }

        let result = patients.len().to_string();
        let resultData = Box::new(ResultData {
            id: Uuid::default(),
            result,
        });

        repository.result = Some(resultData);
        return Ok(());
    }

    Err(WeldsError::RowNowFound)
}
