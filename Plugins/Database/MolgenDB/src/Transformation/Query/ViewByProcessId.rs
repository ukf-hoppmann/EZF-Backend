/// Asynchronously creates a view by process ID, retrieving patient and process-related data,
/// and populates the provided repository with the results.
///
/// # Arguments
/// * `processes` - A reference to a vector of `DbState<DBProcess>` representing available processes.
/// * `expressions` - A reference to a vector of strings containing query expressions and parameters.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where results will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
/// * `Ok(())` if the operation was successful.
/// * `Err(WeldsError)` if any error occurred during data retrieval or processing.
///
/// # Details
/// - Parses query parameters from `expressions`.
/// - Finds the process by ID and retrieves associated process values.
/// - For each process value, fetches related patients, applies optional filters, and populates patient data.
/// - Retrieves patient identifiers and attaches them to each patient.
/// - For each process value, fetches associated forms and their fields, adding them to the repository.
/// - Utilizes caching and filtering mechanisms for efficient data access.
/// - Returns an error if the process is not found.
///
/// # Errors
/// Returns `WeldsError::RowNowFound` if the process with the specified ID does not exist.
use crate::{
    DataAccess::{PatientReader::PatientReader::readPatientTable, SqlScripts::GetQueryExpression},
    Filtering::CachedFilterManager::{
        CacheFactory::{createFilterManager, getTableFilterResults, SingletonReader},
        CREATEDBY_COLUMN, ID_COLUMN, PROCESSID_COLUMN, SELECT_EXTENSION_VIEWTABLE_PART,
        SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART,
    },
    InternalData::{
        process::DBProcess,
        Scheme::{PatientIdentifierListResultData, ProcessValueIdsByProcessIdResultData},
    },
    Transformation::Query::{
        FormFieldsByFormId::CreateFormFieldsByFormId,
        FormListByProcessId::CreateFormlistByProcessId, UserGroups::CreateUserGroupIds,
    },
};
use dyn_fmt::AsStrFormatExt;
use std::{collections::HashMap, sync::OnceLock};
use strfmt::strfmt;
use welds::{state::DbState, Client, WeldsError};
use Common::{
    Database::{MsSqlWorker::fetchDataAsync, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::{
    Data::{
        FormCore::Form,
        PatientCore::{Identifier, PatientCore, Sex},
        ProcessCore::Process,
        ViewByProcessCore::{ViewByForm, ViewByPatient, ViewByProcess},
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

    let sqlSelectionHeader = expression.format(&[elements]);

    let processValues;
    if filter.is_none() || !runFilters {
        let sqlExtension = SELECT_EXTENSION_VIEWTABLE_PART.format(&[
            PROCESSID_COLUMN,
            &format!("'{}'", processId),
            CREATEDBY_COLUMN,
            elements,
        ]);
        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("filtered_table_conditions".to_string(), String::default());
        let mut sqlExpression = strfmt(&sqlSelectionHeader, &vars).unwrap();
        sqlExpression = format!("{}\n{}", sqlExpression, sqlExtension);
        processValues =
            fetchDataAsync::<ProcessValueIdsByProcessIdResultData>(&sqlExpression, &[], connector)
                .await?;
    } else {
        let sqlExtension = SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART.format(&[
            PROCESSID_COLUMN,
            &format!("'{}'", processId),
            CREATEDBY_COLUMN,
            elements,
        ]);
        processValues = getTableFilterResults::<Process, ProcessValueIdsByProcessIdResultData>(
            &INSTANCE,
            None,
            &sqlSelectionHeader,
            &sqlExtension,
            filterUri,
            connector,
        )
        .await?;
    }

    let foundProcessOption = processes
        .iter()
        .enumerate()
        .find(|s| s.1.id.eq(&processId.to_lowercase()));

    if foundProcessOption.is_some() && !processValues.is_empty() {
        let mut viewByProcess = ViewByProcess::default();

        let patientIds = processValues
            .iter()
            .map(|x| format!("'{}'", x.patient_id))
            .collect::<Vec<_>>()
            .join(",");

        let patients = readPatientTable(ID_COLUMN, &patientIds, connector).await?;

        for processValue in processValues.iter() {
            let foundPatient = patients.iter().find(|s| s.id.eq(&processValue.patient_id));
            if let Some(patient) = foundPatient.as_ref() {
                let mut viewByPatient = ViewByPatient::default();

                let mut patientCore = PatientCore::default();
                patientCore.id = Some(patient.id.clone());
                patientCore.first_name = patient.first_name.as_ref().unwrap().clone();
                patientCore.last_name = patient.last_name.as_ref().unwrap().clone();
                patientCore.primary_hospital_id =
                    patient.primary_hospital_id.as_ref().unwrap().clone();
                if patient.date_of_birth.is_some() {
                    patientCore.birth_date = serde_json::Value::from(
                        patient.date_of_birth.as_ref().unwrap().to_string(),
                    );
                }
                match patient.sex.as_ref().unwrap().as_str() {
                    "f" => patientCore.sex = Sex::Female,
                    "m" => patientCore.sex = Sex::Male,
                    _ => patientCore.sex = Sex::Unknown,
                }
                let mut identifiers = Vec::new();
                let ref expression = GetQueryExpression(
                    &QueryType::QueryPatientIdentifierListResultData.to_string(),
                )
                .unwrap();
                let patientIdentifiers = fetchDataAsync::<PatientIdentifierListResultData>(
                    expression,
                    &[&patient.id],
                    connector,
                )
                .await?;
                for patientIdentifier in patientIdentifiers.iter() {
                    identifiers.push(Identifier {
                        identifierType: patientIdentifier.identifier_type.as_ref().unwrap().clone(),
                        value: Some(patientIdentifier.identifier_value.as_ref().unwrap().clone()),
                    });
                }

                patientCore.identifiers = identifiers.clone();
                viewByPatient.patient = patientCore.clone();

                let processValueId = processValue.procvalueId.clone();
                let params = format!(
                    "{};*:{}",
                    processValueId,
                    QueryType::QueryFormListResultData.to_string(),
                );
                let ref expressions = vec![params];

                // get forms
                let ref mut formsrepository = Box::new(CoreDataRepository::default());
                CreateFormlistByProcessId(processes, expressions, formsrepository, connector)
                    .await?;

                let processlist = formsrepository
                    .molgenDbData
                    .iter()
                    .map(|x| {
                        let processCore = x.downcast_ref::<Process>().unwrap().clone();
                        processCore
                    })
                    .collect::<Vec<_>>();
                let process = (*processlist).first().unwrap().clone();

                for form in process.forms.as_ref().unwrap().iter() {
                    let params = format!(
                        "{};*;{}:{}:{}",
                        processValueId,
                        form.form_id.as_ref().unwrap(),
                        QueryType::QueryFormListResultData.to_string(),
                        QueryType::QueryFieldListResultData.to_string(),
                    );
                    let ref expressions = vec![params];

                    // get fields
                    let ref mut fieldsrepository = Box::new(CoreDataRepository::default());
                    CreateFormFieldsByFormId(processes, expressions, fieldsrepository, connector)
                        .await?;
                    let fieldslist = fieldsrepository
                        .molgenDbData
                        .iter()
                        .map(|x| {
                            let form = x.downcast_ref::<Form>().unwrap();
                            form.form_fields.clone().unwrap()
                        })
                        .collect::<Vec<_>>()
                        .first()
                        .unwrap()
                        .clone();
                    let viewByForm = ViewByForm {
                        form_id: form.form_id.as_ref().unwrap().clone(),
                        fields: fieldslist.clone(),
                    };
                    viewByPatient.fieldsByForms.push(viewByForm);
                }

                viewByProcess.patientsByProcess.push(viewByPatient);
            }
        }

        repository
            .molgenDbData
            .push(Box::new(viewByProcess.clone()));

        return Ok(());
    }

    Err(WeldsError::RowNowFound)
}
