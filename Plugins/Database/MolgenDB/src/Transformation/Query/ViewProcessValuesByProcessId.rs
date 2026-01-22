/// Retrieves and processes view data for process values by a given process ID.
///
/// This asynchronous function performs the following steps:
/// - Parses input expressions to extract the working user, SQL expression, and optional filter.
/// - Handles user group support and reorganizes user groups if enabled.
/// - Creates user group IDs for the current user context.
/// - Optionally applies filters to the query if a filter is provided.
/// - Extracts the process ID from the filter URI and formats it for SQL usage.
/// - Formats the SQL query with the process ID and user group elements.
/// - Executes the query to retrieve process value results, applying filters if necessary.
/// - Constructs ordered sets of patients and form fields from the query results.
/// - For each patient, builds a `PatientCore` object, including identifiers and demographic data.
/// - For each form associated with the patient, populates field values based on the result data,
///   converting them to appropriate JSON types according to their field type.
/// - Aggregates the processed data into a `ViewByProcess` structure, grouping patients and their forms.
/// - If any patients are found, stores the result in the repository and returns `Ok(())`.
/// - Returns a `RowNowFound` error if no patients are found.
///
/// # Arguments
/// * `expressions` - A vector of strings containing the working user, SQL expression, and optional filter.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` for storing the results.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
/// * `Ok(())` if the process values are successfully retrieved and stored in the repository.
/// * `Err(WeldsError)` if an error occurs during processing or if no data is found.
///
/// # Errors
/// Returns an error if:
/// - The process ID cannot be extracted from the filter URI.
/// - The SQL expression cannot be generated.
/// - The database query fails.
/// - No process values are found for the given process ID.
///
/// # Example
/// ```ignore
/// let result = GetViewProcessValuesByProcessId(&expressions, &mut repository, connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedViewFilterManager::ViewCacheFactory::{
        createFilterManager, getTableFilterResults, SingletonReader,
    },
    InternalData::Scheme::{
        PatientIdentifierListResultData, ProcessViewModels::ProcessValueViewResultData,
    },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use ordermap::OrderSet;
use std::sync::OnceLock;
use welds::{Client, WeldsError};
use Common::{
    Database::{FilterTableKey, MsSqlWorker::fetchDataAsync, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::{
    Data::{
        FieldCore::Field,
        PatientCore::{Identifier, PatientCore, Sex},
    },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetViewProcessValuesByProcessId(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    static INSTANCE: OnceLock<SingletonReader<ProcessValueViewResultData>> = OnceLock::new();
    let mut runFilters = false;
    let mut filterUri = "";

    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref workingUser = options.iter().nth(0).unwrap().to_string();
    let ref sqlExpression = GetQueryExpression(*options.iter().nth(1).as_ref().unwrap()).unwrap();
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

    let ref processIdStatement = format!("'{}'", processId);
    let ref mut sqlQuery =
        sqlExpression.format(&[processIdStatement, elements, processIdStatement, elements]);

    let processValues = getTableFilterResults::<ProcessValueViewResultData>(
        &INSTANCE, sqlQuery, runFilters, filterUri, connector,
    )
    .await?;

    let hashedOrderedPatients = processValues
        .iter()
        .map(|x| {
            (
                String::from(&x.process_value_id),
                crate::Filtering::CachedViewFilterManager::HashedOrderedProcessViewValues {
                    patient_id: x.patientId.clone(),
                    date_of_birth: x.date_of_birth,
                    first_name: x.first_name.clone(),
                    last_name: x.last_name.clone(),
                    primary_hospital_id: x.primary_hospital_id.clone(),
                    sex: x.sex.clone(),
                },
            )
        })
        .collect::<OrderSet<(
            String,
            crate::Filtering::CachedViewFilterManager::HashedOrderedProcessViewValues,
        )>>();

    let hashedFormFields = processValues
        .iter()
        .map(|x| {
            (
                String::from(x.formId.as_str()),
                Field {
                    field_id: Some(x.fieldId.clone()),
                    field_name: x.fieldName.clone(),
                    field_abbreviation: Some(x.fieldAbbreviation.clone()),
                    field_label: Some(x.fieldLabel.clone()),
                    field_type: x.fieldType.clone(),
                    field_mandatory: Some(x.fieldMandatory),
                    field_value: serde_json::Value::Null,
                    field_order: Some(x.fieldPos),
                    active: Some(x.fieldActive),
                    enum_options: None,
                    enum_values: None,
                },
            )
        })
        .collect::<OrderSet<(String, Field)>>();

    let mut viewByProcess = Entities::Data::ViewByProcessCore::ViewByProcess::default();
    for patient in hashedOrderedPatients.iter() {
        let ref processValueId = patient.0;
        let mut viewByPatient = Entities::Data::ViewByProcessCore::ViewByPatient::default();
        let mut patientCore = PatientCore::default();
        patientCore.id = Some(patient.1.patient_id.clone());
        patientCore.first_name = patient.1.first_name.as_ref().unwrap().clone();
        patientCore.last_name = patient.1.last_name.as_ref().unwrap().clone();
        patientCore.primary_hospital_id = patient.1.primary_hospital_id.as_ref().unwrap().clone();
        if patient.1.date_of_birth.is_some() {
            patientCore.date_of_birth =
                serde_json::Value::from(patient.1.date_of_birth.as_ref().unwrap().to_string());
        }
        match patient.1.sex.as_ref().unwrap().as_str() {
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
            &[&patientCore.id], // is patient id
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

        let ref formIds = hashedFormFields
            .iter()
            .map(|ff| ff.0.clone())
            .collect::<OrderSet<_>>();

        for formId in formIds.iter() {
            let ref mut fields = hashedFormFields
                .iter()
                .filter(|fv| fv.0.eq(formId))
                .map(|fv| fv.1.clone())
                .collect::<Vec<_>>();

            for field in fields.iter_mut() {
                let foundValue = processValues.iter().find(|pv| {
                    pv.process_value_id.eq(processValueId)
                        && pv.formId.eq(formId.as_str())
                        && pv.fieldId.eq(field.field_id.as_ref().unwrap())
                });

                if let Some(found) = foundValue {
                    let tableCode = field.field_type.to_uppercase().parse::<FilterTableKey>();
                    let fieldValue = match tableCode {
                        Ok(FilterTableKey::STR) => {
                            if found.textValue.is_some() {
                                serde_json::Value::String(found.textValue.as_ref().unwrap().clone())
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        Ok(FilterTableKey::BOOL) => {
                            if found.boolValue.is_some() {
                                serde_json::Value::Bool(found.boolValue.unwrap())
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        Ok(FilterTableKey::DATE) => {
                            if found.datetimeValue.is_some() {
                                serde_json::Value::from(
                                    found.datetimeValue.as_ref().unwrap().date().to_string(),
                                )
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        Ok(FilterTableKey::FLOAT) | Ok(FilterTableKey::INTEGER) => {
                            if found.numberValue.is_some() {
                                serde_json::Value::from(found.numberValue.as_ref().unwrap().clone())
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        Ok(FilterTableKey::ENUM) => {
                            if found.enumValue.is_some() {
                                serde_json::Value::from(found.enumValue.as_ref().unwrap().clone())
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        _ => serde_json::Value::Null,
                    };

                    field.field_value = fieldValue;
                }
            }

            let viewByForm = Entities::Data::ViewByProcessCore::ViewByForm {
                form_id: formId.clone(),
                fields: fields.clone(),
            };
            viewByPatient.fieldsByForms.push(viewByForm);
        }

        viewByPatient.patient = patientCore.clone();
        viewByProcess.patientsByProcess.push(viewByPatient);
    }

    if !viewByProcess.patientsByProcess.is_empty() {
        repository
            .molgenDbData
            .push(Box::new(viewByProcess.clone()));

        return Ok(());
    }

    Err(WeldsError::RowNowFound)
}
