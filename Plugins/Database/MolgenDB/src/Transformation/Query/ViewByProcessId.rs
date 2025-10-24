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
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::{
        CacheFactory::{createFilterManager, getTableFilterResults, SingletonReader},
        CREATEDBY_COLUMN, PROCESSID_COLUMN, SELECT_EXTENSION_VIEWTABLE_PART,
        SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART,
    },
    InternalData::{
        process::DBProcess,
        Scheme::{
            PatientIdentifierListResultData, ProcessFieldsByFormsResultData,
            ProcessValueIdsByProcessIdResultData, ProcessViewTableResultData,
        },
    },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};
use strfmt::strfmt;
use welds::{state::DbState, Client, WeldsError};
use Common::{
    Database::{MsSqlWorker::fetchDataAsync, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::{
    Data::{
        FieldCore::Field,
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

    let sqlExtension;
    let processValues;
    if filter.is_none() || !runFilters {
        sqlExtension = SELECT_EXTENSION_VIEWTABLE_PART.format(&[
            PROCESSID_COLUMN,
            &format!("'{}'", processId),
            CREATEDBY_COLUMN,
            elements,
        ]);
        // let mut vars: HashMap<String, String> = HashMap::new();
        // vars.insert("filtered_table_conditions".to_string(), String::default());
        // let mut sqlExpression = strfmt(&sqlSelectionHeader, &vars).unwrap();s
        // sqlExpression = format!("{}\n{}", sqlExpression, sqlExtension);
        // processValues =
        //     fetchDataAsync::<ProcessValueIdsByProcessIdResultData>(&sqlExpression, &[], connector)
        //         .await?;
    } else {
        sqlExtension = SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART.format(&[
            PROCESSID_COLUMN,
            &format!("'{}'", processId),
            CREATEDBY_COLUMN,
            elements,
        ]);
        // processValues = getTableFilterResults::<Process, ProcessValueIdsByProcessIdResultData>(
        //     &INSTANCE,
        //     None,
        //     &sqlSelectionHeader,
        //     &sqlExtension,
        //     filterUri,
        //     connector,
        // )
        // .await?;
    }

    processValues = getTableFilterResults::<Process, ProcessValueIdsByProcessIdResultData>(
        &INSTANCE,
        None,
        &sqlSelectionHeader,
        &sqlExtension,
        filterUri,
        connector,
    )
    .await?;

    let foundProcessOption = processes
        .iter()
        .enumerate()
        .find(|s| s.1.id.eq(&processId.to_lowercase()));

    if foundProcessOption.is_some() && !processValues.is_empty() {
        let mut viewByProcess = ViewByProcess::default();

        let ref patientIds = processValues
            .iter()
            .map(|x| format!("''{}''", x.patient_id))
            .collect::<Vec<_>>()
            .join(",");

        let mut sqlExpression =
            GetQueryExpression(&QueryType::QueryProcessViewTableResultData.to_string()).unwrap();
        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("PROCID".to_string(), format!("''{}''", processId));
        vars.insert("PATIENTIDS".to_string(), format!("({})", patientIds));
        sqlExpression = strfmt(&sqlExpression, &vars).unwrap();

        let processViewTableResultData =
            fetchDataAsync::<ProcessViewTableResultData>(&sqlExpression, &[], connector).await?;

        sqlExpression =
            GetQueryExpression(&QueryType::QueryProcessFieldsByFormResultData.to_string()).unwrap();
        let processFieldsByFormsResultData = fetchDataAsync::<ProcessFieldsByFormsResultData>(
            &sqlExpression,
            &[processId],
            connector,
        )
        .await?;

        let mut formHash: HashMap<String, HashMap<String, ViewByForm>> = HashMap::new();
        let fields = processFieldsByFormsResultData
            .iter()
            .map(|x| {
                (
                    String::from(x.form_id.as_str()),
                    Field {
                        field_id: Some(x.field_id.clone()),
                        field_name: x.field_name.clone(),
                        field_abbreviation: Some(x.field_abbreviation.clone()),
                        field_label: Some(x.field_label.clone()),
                        field_type: x.field_type.clone(),
                        field_mandatory: Some(x.field_mandatory),
                        field_value: serde_json::Value::Null,
                        field_order: Some(x.field_order),
                        active: Some(x.active),
                        enum_values: None,
                    },
                )
            })
            .collect::<HashSet<(String, Field)>>();

        let mut hashedFields: HashMap<String, Vec<Field>> =
            fields
                .iter()
                .cloned()
                .fold(HashMap::new(), |mut acc, (form_id, field)| {
                    acc.entry(form_id).or_insert_with(Vec::new).push(field);
                    acc
                });

        for tableView in processViewTableResultData.iter() {
            if !formHash.contains_key(&tableView.patientId) {
                formHash.insert(tableView.patientId.clone(), HashMap::default());
            }

            let map = formHash.get_mut(&tableView.patientId).unwrap();
            if !map.contains_key(&tableView.formId) {
                let form_id = tableView.formId.clone();
                map.insert(
                    form_id.clone(),
                    ViewByForm {
                        form_id,
                        fields: Vec::new(),
                    },
                );
            }

            let viewByForm = map.get_mut(&tableView.formId).unwrap();
            let mut mappedFields = viewByForm.fields.clone();

            let fieldOption = hashedFields.iter_mut().find(|s| s.0.eq(&tableView.formId));
            if let Some(fieldTuple) = fieldOption {
                if !tableView.text_field_id.is_empty() {
                    let fieldOption = fieldTuple
                        .1
                        .iter_mut()
                        .find(|s| s.field_id.as_ref().unwrap().eq(&tableView.text_field_id));
                    let field = fieldOption.unwrap();
                    field.field_value =
                        serde_json::Value::from(tableView.text_value.as_ref().unwrap().clone());
                    mappedFields.push(field.clone());
                }
                if !tableView.date_field_id.is_empty() {
                    let fieldOption = fieldTuple
                        .1
                        .iter_mut()
                        .find(|s| s.field_id.as_ref().unwrap().eq(&tableView.date_field_id));
                    let field = fieldOption.unwrap();
                    field.field_value =
                        serde_json::Value::from(tableView.date_value.as_ref().unwrap().to_string());
                    mappedFields.push(field.clone());
                }
                if !tableView.bool_field_id.is_empty() {
                    let fieldOption = fieldTuple
                        .1
                        .iter_mut()
                        .find(|s| s.field_id.as_ref().unwrap().eq(&tableView.bool_field_id));
                    let field = fieldOption.unwrap();
                    field.field_value = serde_json::Value::from(tableView.bool_value);
                    mappedFields.push(field.clone());
                }
                if !tableView.number_field_id.is_empty() {
                    let fieldOption = fieldTuple
                        .1
                        .iter_mut()
                        .find(|s| s.field_id.as_ref().unwrap().eq(&tableView.number_field_id));
                    let field = fieldOption.unwrap();
                    field.field_value = serde_json::Value::from(tableView.number_value);
                    mappedFields.push(field.clone());
                }
                if !tableView.enum_field_id.is_empty() {
                    let fieldOption = fieldTuple
                        .1
                        .iter_mut()
                        .find(|s| s.field_id.as_ref().unwrap().eq(&tableView.enum_field_id));
                    let field = fieldOption.unwrap();
                    field.field_value =
                        serde_json::Value::from(tableView.enum_value.as_ref().unwrap().clone());
                    mappedFields.push(field.clone());
                }
            }
            viewByForm.fields = mappedFields;
        }

        for processValue in processValues.iter() {
            let mut viewByPatient = ViewByPatient::default();
            let mut patientCore = PatientCore::default();

            viewByPatient.fieldsByForms = formHash
                .clone()
                .into_iter()
                .find(|(k, _v)| k.eq(&processValue.patient_id))
                .unwrap_or_default()
                .1
                .iter()
                .map(|(_k, v)| v.clone())
                .collect::<Vec<_>>();

            patientCore.id = Some(processValue.patient_id.clone());
            patientCore.first_name = processValue.first_name.as_ref().unwrap().clone();
            patientCore.last_name = processValue.last_name.as_ref().unwrap().clone();
            patientCore.primary_hospital_id =
                processValue.primary_hospital_id.as_ref().unwrap().clone();
            if processValue.date_of_birth.is_some() {
                patientCore.birth_date = serde_json::Value::from(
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

            // // if !identifiers.is_empty() {
            // //     patientCore.identifiers = Some(identifiers.clone());
            // // }
            // // viewByProcess.patientsByProcess.push(patientCore.clone());

            // let processValueId = processValue.procvalueId.clone();
            // let params = format!(
            //     "{};*:{}",
            //     processValueId,
            //     QueryType::QueryFormListResultData.to_string(),
            // );
            // let ref expressions = vec![params];

            // // get forms
            // let ref mut formsrepository = Box::new(CoreDataRepository::default());
            // CreateFormlistByProcessId(processes, expressions, formsrepository, connector).await?;

            // let processlist = formsrepository
            //     .molgenDbData
            //     .iter()
            //     .map(|x| {
            //         let processCore = x.downcast_ref::<Process>().unwrap().clone();
            //         processCore
            //     })
            //     .collect::<Vec<_>>();
            // let process = (*processlist).first().unwrap().clone();

            // for form in process.forms.as_ref().unwrap().iter() {
            //     let params = format!(
            //         "{};*;{}:{}:{}",
            //         processValueId,
            //         form.form_id.as_ref().unwrap(),
            //         QueryType::QueryFormListResultData.to_string(),
            //         QueryType::QueryFieldListResultData.to_string(),
            //     );
            //     let ref expressions = vec![params];

            //     // get fields
            //     let ref mut fieldsrepository = Box::new(CoreDataRepository::default());
            //     CreateFormFieldsByFormId(processes, expressions, fieldsrepository, connector)
            //         .await?;

            //     let fieldslist = fieldsrepository
            //         .molgenDbData
            //         .iter()
            //         .flat_map(|x| {
            //             let form = x.downcast_ref::<Form>().unwrap();
            //             form.form_fields.clone().unwrap_or_default()
            //         })
            //         .collect::<Vec<_>>();

            //     let viewByForm = ViewByForm {
            //         form_id: form.form_id.as_ref().unwrap().clone(),
            //         fields: fieldslist.clone(),
            //     };
            //     viewByPatient.fieldsByForms.push(viewByForm);
            //     // let found = viewByProcess
            //     //     .fieldsByProcess
            //     //     .iter_mut()
            //     //     .find(|s| s.form_id.eq(form.form_id.as_ref().unwrap()));
            //     // if found.is_none() {
            //     //     viewByProcess.fieldsByProcess.push(FieldsByProcess {
            //     //         form_id: form.form_id.as_ref().unwrap().clone(),
            //     //         fields: vec![(processValue.patient_id.clone(), fieldslist)],
            //     //     });
            //     // } else {
            //     //     let fieldsByProcess = found.unwrap();
            //     //     fieldsByProcess
            //     //         .fields
            //     //         .push((processValue.patient_id.clone(), fieldslist));
            //     // }
            // }

            viewByProcess.patientsByProcess.push(viewByPatient);
        }

        repository
            .molgenDbData
            .push(Box::new(viewByProcess.clone()));

        return Ok(());
    }

    Err(WeldsError::RowNowFound)
}
