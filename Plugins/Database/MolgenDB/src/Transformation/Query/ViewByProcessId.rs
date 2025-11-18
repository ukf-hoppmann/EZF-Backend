/// Asynchronously creates a `ViewByProcess` object for a given process ID, applying optional filters and user group logic.
///
/// # Arguments
///
/// * `processes` - A reference to a vector of `DbState<DBProcess>` representing the available processes.
/// * `expressions` - A reference to a vector of `String` containing query expressions and options.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting view will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// * `Ok(())` if the view was successfully created and added to the repository.
/// * `Err(WeldsError)` if an error occurred during the process, such as missing process ID or database errors.
///
/// # Behavior
///
/// - Parses the provided expressions to extract the working user, query expression, and optional filter.
/// - Handles user group support and reorganizes user groups if enabled.
/// - Applies filters if provided, using a filter manager and filter URI.
/// - Retrieves process values from the database based on the process ID and filters.
/// - Constructs a `ViewByProcess` object, populating it with patient and form data.
/// - Fetches patient identifiers and attaches them to the corresponding patient core data.
/// - Stores the resulting view in the provided repository.
///
/// # Errors
///
/// Returns a `WeldsError` if:
/// - The process ID is missing or invalid.
/// - Database queries fail.
/// - No matching process is found.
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

    if foundProcessOption.is_some() && !processValues.is_empty() {
        let mut viewByProcess = ViewByProcess::default();
        let mut formHash = HashMap::default();

        createFilteredViewByProcess(
            &INSTANCE,
            processId,
            &processValues,
            &mut formHash,
            connector,
        )
        .await?;

        for processValue in processValues.iter() {
            let mut viewByPatient = ViewByPatient::default();
            let mut patientCore = PatientCore::default();

            if let Some(foundMap) = formHash
                .iter()
                .find(|(k, _v)| (**k).eq(processValue.patient_id.to_string().as_str()))
            {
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

            patientCore.id = Some(processValue.patient_id.clone());
            patientCore.first_name = processValue.first_name.as_ref().unwrap().clone();
            patientCore.last_name = processValue.last_name.as_ref().unwrap().clone();
            patientCore.primary_hospital_id =
                processValue.primary_hospital_id.as_ref().unwrap().clone();
            if processValue.date_of_birth.is_some() {
                patientCore.date_of_birth = serde_json::Value::from(
                    processValue.date_of_birth.as_ref().unwrap().to_string(),
                );
            }
            match processValue.sex.as_ref().unwrap().as_str() {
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
                &[&processValue.id], // is patient id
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
