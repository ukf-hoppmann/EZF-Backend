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
        PatientIdentifierListResultData,
        ProcessViewModels::{
            stripslashes, AggregatedPatientsResultData, AggregatedPivotColumns, FieldValue,
            PatientRow,
        },
    },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use ordermap::OrderMap;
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
    static INSTANCE: OnceLock<SingletonReader<AggregatedPatientsResultData>> = OnceLock::new();
    let mut runFilters = false;
    let mut filterUri = "";

    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref workingUser = options.iter().nth(0).unwrap().to_string();
    let ref sqlPivotColumnsExpression =
        GetQueryExpression(*options.iter().nth(1).as_ref().unwrap()).unwrap();
    let ref sqlTableExpression =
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
        sqlTableExpression.format(&[&format!("'{}'", processId), pivotColumns, elements]);

    let patientResult = getTableFilterResults::<AggregatedPatientsResultData>(
        &INSTANCE, sqlQuery, runFilters, filterUri, connector,
    )
    .await?;

    if !patientResult.is_empty() {
        let mut viewByProcess = Entities::Data::ViewByProcessCore::ViewByProcess::default();
        let patientsResult = serde_json::from_str::<Vec<PatientRow>>(
            &patientResult.first().as_ref().unwrap().resultJson,
        );
        if let Ok(patients) = patientsResult.as_ref() {
            for patient in patients.iter() {
                let mut viewByPatient = Entities::Data::ViewByProcessCore::ViewByPatient::default();
                let mut patientCore = PatientCore::default();

                // let hashedFormFields = patient
                //     .fields
                //     .iter()
                //     .map(|x| {
                //         let s = stripslashes(&x.1.to_string().trim_matches(&['\"']))
                //             .unwrap_or_default();
                //         let fieldResult = serde_json::from_str::<FieldValue>(&s).unwrap();
                //         (
                //             fieldResult.formId.unwrap(),
                //             Field {
                //                 field_id: fieldResult.fieldId.clone(),
                //                 field_name: fieldResult.fieldName.unwrap(),
                //                 field_abbreviation: fieldResult.fieldAbbreviation.clone(),
                //                 field_label: fieldResult.fieldLabel.clone(),
                //                 field_type: fieldResult.fieldType.unwrap(),
                //                 field_mandatory: fieldResult.fieldMandatory,
                //                 field_value: serde_json::Value::Null,
                //                 field_order: fieldResult.fieldPos,
                //                 active: fieldResult.fieldActive,
                //                 enum_options: None,
                //                 enum_values: None,
                //             },
                //         )
                //     })
                //     .collect::<OrderSet<(String, Field)>>();

                patientCore.id = Some(patient.patient_id.to_string());
                patientCore.first_name = patient.first_name.clone();
                patientCore.last_name = patient.last_name.clone();
                patientCore.primary_hospital_id = patient.primary_hospital_id.clone();
                patientCore.date_of_birth = serde_json::Value::from(patient.date_of_birth.clone());
                match patient.sex.as_str() {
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

                let mut parseOk = true;
                let mut viewByFormHash = OrderMap::new();
                for field in patient.fields.iter() {
                    let s = stripslashes(&field.1.to_string().trim_matches(&['\"']))
                        .unwrap_or_default();
                    let ref fieldParseResult = serde_json::from_str::<FieldValue>(&s);
                    parseOk = parseOk && fieldParseResult.is_ok();
                    if !parseOk {
                        break;
                    }

                    let fieldResult = fieldParseResult.as_ref().unwrap();
                    let formId = fieldResult.formId.to_lowercase();
                    let formPos = fieldResult.formPos.as_ref().unwrap().clone();
                    if !viewByFormHash.contains_key(&formId) {
                        viewByFormHash.insert(formId.clone(), (formPos, Vec::default()));
                    }

                    let mut field = Field {
                        field_id: Some(fieldResult.fieldId.to_lowercase()),
                        field_name: fieldResult.fieldName.as_ref().unwrap().clone(),
                        field_abbreviation: fieldResult.fieldAbbreviation.clone(),
                        field_label: fieldResult.fieldLabel.clone(),
                        field_type: fieldResult.fieldType.as_ref().unwrap().clone(),
                        field_mandatory: fieldResult.fieldMandatory,
                        field_value: serde_json::Value::Null,
                        field_order: fieldResult.fieldPos,
                        active: fieldResult.fieldActive,
                        enum_options: None,
                        enum_values: None,
                    };

                    let tableCode = field.field_type.to_uppercase().parse::<FilterTableKey>();
                    let fieldValue = match tableCode {
                        Ok(FilterTableKey::STR) => {
                            if fieldResult.textvalue.is_some() {
                                serde_json::Value::String(
                                    fieldResult.textvalue.as_ref().unwrap().clone(),
                                )
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        Ok(FilterTableKey::BOOL) => {
                            if fieldResult.boolvalue.is_some() {
                                serde_json::Value::Bool(fieldResult.boolvalue.unwrap())
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        Ok(FilterTableKey::DATE) => {
                            if fieldResult.datevalue.is_some() {
                                let ref dateStr =
                                    fieldResult.datevalue.as_ref().unwrap().to_string();
                                let date = match chrono::NaiveDateTime::parse_from_str(
                                    dateStr,
                                    "%Y-%m-%dT%H:%M:%S",
                                ) {
                                    Ok(date) => date.date(),
                                    Err(_) => {
                                        chrono::NaiveDate::parse_from_str(dateStr, "%Y-%m-%d")
                                            .unwrap_or_default()
                                    }
                                };

                                serde_json::Value::from(date.to_string())
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        Ok(FilterTableKey::FLOAT) | Ok(FilterTableKey::INTEGER) => {
                            if fieldResult.numbervalue.is_some() {
                                serde_json::Value::from(
                                    fieldResult.numbervalue.as_ref().unwrap().clone(),
                                )
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        Ok(FilterTableKey::ENUM) => {
                            if fieldResult.enumvalue.is_some() {
                                serde_json::Value::from(
                                    fieldResult.enumvalue.as_ref().unwrap().clone(),
                                )
                            } else {
                                serde_json::Value::Null
                            }
                        }
                        _ => serde_json::Value::Null,
                    };

                    field.field_value = fieldValue;
                    viewByFormHash.get_mut(&formId).unwrap().1.push(field);
                }

                // if !parseOk {
                //     continue;
                // }

                // Convert to Vec, sort by form position, then build the result
                let mut form_vec: Vec<_> = viewByFormHash.into_iter().collect();
                form_vec.sort_by_key(|f| f.1 .0.clone());

                let viewByForms = form_vec
                    .iter_mut()
                    .map(|fv| {
                        fv.1 .1.sort_by_key(|f| f.field_order);
                        Entities::Data::ViewByProcessCore::ViewByForm {
                            form_id: fv.0.clone(),
                            fields: fv.1 .1.clone(),
                        }
                    })
                    .collect::<Vec<_>>();
                viewByPatient.fieldsByForms = viewByForms.clone();
                viewByPatient.patient = patientCore.clone();
                viewByProcess.patientsByProcess.push(viewByPatient);
            }
        } else {
            println!("{}", patientsResult.as_ref().err().unwrap().to_string());
            return Err(WeldsError::Other(anyhow::anyhow!(patientsResult
                .as_ref()
                .err()
                .unwrap()
                .to_string())));
        }

        if !viewByProcess.patientsByProcess.is_empty() {
            repository
                .molgenDbData
                .push(Box::new(viewByProcess.clone()));

            return Ok(());
        }
    }

    Err(WeldsError::RowNowFound)
}
