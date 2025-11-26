/// Asynchronously creates a `ViewByProcess` object for a given process ID, applying optional filters and user group restrictions.
///
/// # Arguments
///
/// * `processes` - A reference to a vector of `DbState<DBProcess>` representing the available processes.
/// * `expressions` - A reference to a vector of strings containing query expressions and options. The first element is expected to be a semicolon-separated string with the working user, query expression, and optional filter.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting `ViewByProcess` will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns `Ok(())` if the view was successfully created and added to the repository, or a `WeldsError` if an error occurred (e.g., process not found).
///
/// # Errors
///
/// Returns `WeldsError::Other` if the process ID is missing from the query, or `WeldsError::RowNowFound` if no matching process or process values are found.
///
/// # Details
///
/// - Parses the input expressions to extract the working user, query expression, and optional filter.
/// - Handles user group support and reorganizes user groups if enabled.
/// - Applies filters if provided, using a filter manager and filter URI.
/// - Retrieves process values from the database, applying filters as needed.
/// - For each matching process value, constructs a `ViewByPatient` with patient core data and identifiers.
/// - Assembles the results into a `ViewByProcess` and stores it in the provided repository.
///
/// # Example
///
/// ```ignore
/// let result = CreateViewByProcessId(&processes, &expressions, &mut repository, &connector).await;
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
    InternalData::{
        process::DBProcess,
        Scheme::{PatientIdentifierListResultData, ProcessValueIdsByProcessIdResultData},
    },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use ordermap::OrderSet;
use std::{collections::HashMap, sync::OnceLock};
use welds::{state::DbState, Client, WeldsError};
use Common::{
    Database::{MsSqlWorker::fetchDataAsync, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::{
    Data::{
        PatientCore::{Identifier, PatientCore, Sex},
        ProcessCore::Process,
        ViewByProcessCore::{ViewByPatient, ViewByProcess},
    },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

pub(crate) async fn CreateViewByProcessId(
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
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

    let ref filter = getUrlQueryValueByKey(filterUri, &UriQueryKey::Filter.to_string());
    let ref processId = getUrlQueryValueByKey(filterUri, &UriQueryKey::PId.to_string())
        .ok_or_else(|| {
            WeldsError::Other(anyhow::anyhow!("No correct process id found in the query."))
        })?;

    let sqlExtension;
    let processValues;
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

    processValues = getTableFilterResults::<Process, ProcessValueIdsByProcessIdResultData>(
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

    let hashedOrderedProcessValues = processValues
        .iter()
        .map(|x| {
            (
                String::from(&x.procvalueId),
                crate::Filtering::CachedFilterManager::HashedOrderedProcessValueIds {
                    patient_id: x.patient_id.clone(),
                    date_of_birth: x.date_of_birth,
                    first_name: x.first_name.clone(),
                    id: x.id.clone(),
                    last_name: x.last_name.clone(),
                    primary_hospital_id: x.primary_hospital_id.clone(),
                    sex: x.sex.clone(),
                },
            )
        })
        .collect::<OrderSet<(
            String,
            crate::Filtering::CachedFilterManager::HashedOrderedProcessValueIds,
        )>>();

    if foundProcessOption.is_some() && !processValues.is_empty() {
        let mut viewByProcess = ViewByProcess::default();
        let mut formHash = HashMap::default();

        let ref patientIds = hashedOrderedProcessValues
            .iter()
            .map(|x| x.1.patient_id.clone())
            .collect::<Vec<_>>();

        createFilteredViewByProcess(&INSTANCE, processId, patientIds, &mut formHash, connector)
            .await?;

        for hashedIds in hashedOrderedProcessValues.iter() {
            let mut viewByPatient = ViewByPatient::default();
            let mut patientCore = PatientCore::default();

            if let Some(foundMap) = formHash.iter().find(|(k, _v)| (**k).eq(&hashedIds.0)) {
                viewByPatient.fieldsByForms = foundMap
                    .1
                    .iter()
                    .map(|(_k, v)| v.clone())
                    .collect::<Vec<_>>();

                if !blankConditions.is_empty() {
                    let s = viewByPatient
                        .fieldsByForms
                        .iter()
                        .map(|s| s.fields.clone())
                        .find(|s| {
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
                }
            }

            patientCore.id = Some(hashedIds.1.patient_id.clone());
            patientCore.first_name = hashedIds.1.first_name.as_ref().unwrap().clone();
            patientCore.last_name = hashedIds.1.last_name.as_ref().unwrap().clone();
            patientCore.primary_hospital_id =
                hashedIds.1.primary_hospital_id.as_ref().unwrap().clone();
            if hashedIds.1.date_of_birth.is_some() {
                patientCore.date_of_birth = serde_json::Value::from(
                    hashedIds.1.date_of_birth.as_ref().unwrap().to_string(),
                );
            }
            match hashedIds.1.sex.as_ref().unwrap().as_str() {
                "f" => patientCore.sex = Sex::Female,
                "m" => patientCore.sex = Sex::Male,
                _ => patientCore.sex = Sex::Unknown,
            }
            let mut identifiers = Vec::new();
            let ref expression =
                GetQueryExpression(&QueryType::QueryPatientIdentifierListResultData.to_string())
                    .unwrap();
            let patientIdentifiers = fetchDataAsync::<PatientIdentifierListResultData>(
                expression,
                &[&hashedIds.1.id], // is patient id
                connector,
            )
            .await?;
            for patientIdentifier in patientIdentifiers.iter() {
                identifiers.push(Identifier {
                    identifierType: patientIdentifier.identifier_type.as_ref().unwrap().clone(),
                    value: Some(patientIdentifier.identifier_value.as_ref().unwrap().clone()),
                });
            }

            if !identifiers.is_empty() {
                patientCore.identifiers = Some(identifiers.clone());
            }

            viewByPatient.patient = patientCore.clone();
            viewByProcess.patientsByProcess.push(viewByPatient);
        }

        repository
            .molgenDbData
            .push(Box::new(viewByProcess.clone()));

        return Ok(());
    }

    Err(WeldsError::RowNowFound)
}
