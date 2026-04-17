/// Retrieves and processes patient data for a given process ID, applying optional filters and user group support.
///
/// This asynchronous function fetches and aggregates patient data associated with a specific process,
/// optionally utilizing cached results and applying filters as specified by the input expressions.
/// It supports user group-based access control and dynamically constructs queries for pivot columns and patient data.
/// The resulting data is structured into view models suitable for further processing or API responses.
///
/// # Parameters
/// - `INSTANCE`: (feature-dependent) A singleton cache reader for `ComplexPatientRow` data.
/// - `expressions`: A vector of strings containing user, SQL expressions, and optional filter information.
/// - `repository`: A mutable reference to a boxed `CoreDataRepository` where the result will be stored.
/// - `connector`: A reference to a database client implementing the `Client` trait.
///
/// # Returns
/// - `Ok(())` if the data was successfully retrieved and processed.
/// - `Err(WeldsError)` if any error occurs during data retrieval, parsing, or processing.
///
/// # Errors
/// Returns a `WeldsError` if:
/// - The process ID or pivot columns cannot be found or parsed.
/// - Database queries fail.
/// - Data parsing fails at any stage.
/// - No matching rows are found (`RowNowFound`).
///
/// # Features
/// - Supports optional caching via the `support_cache` feature.
/// - Handles user group-based filtering and access control.
///
/// # Side Effects
/// - Populates the `molgenDbData` field of the provided `repository` with the processed results.
///
/// # Example
/// ```ignore
/// let result = GetViewProcessValuesByProcessId(&INSTANCE, &expressions, &mut repository, &connector).await;
/// ```
use crate::Filtering::CachedFilterManager::raw_cache_factory::SingletonRawReader;
use crate::Transformation::Query::STATIC_COLUMN_LABEL;
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::raw_cache_factory::{
        create_filter_manager,
        get_cached_data,
        get_table_filter_raw_results,
    },
    InternalData::Scheme::{
        PatientIdentifierListResultData,
        ProcessViewModels::{ AggregatedPivotColumns, ComplexPatientRow, FieldValue },
    },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use dyn_fmt::AsStrFormatExt;
use function_name::named;
use ordermap::OrderMap;
use std::sync::OnceLock;
use welds::{ Client, WeldsError };
use Common::{
    Database::{ FilterTableKey, MsSqlWorker::fetchDataAsync, UriQueryKey },
    Helper::Functions::{ stripslashes, to_static_str },
    Net::getUrlQueryValueByKey,
};
use Entities::{
    Data::{ FieldCore::Field, PatientCore::{ Identifier, PatientCore, Sex } },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

#[named]
pub(crate) async fn GetViewProcessValuesByProcessId(
    #[cfg(
        feature = "support_cache"
    )] INSTANCE: &'static OnceLock<SingletonRawReader<ComplexPatientRow>>,
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    let mut runFilters = false;
    #[cfg(feature = "no_cache_support")]
    static INSTANCE: OnceLock<SingletonRawReader<ComplexPatientRow>> = OnceLock::new();

    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref user = options.get(0).unwrap().to_string();
    let ref sqlPivotColumnsExpression = GetQueryExpression(*options.get(1).unwrap()).unwrap();
    let ref sqlTableExpression = GetQueryExpression(*options.get(2).unwrap()).unwrap();
    let filter = options.get(3);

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
        runFilters = create_filter_manager(&INSTANCE, filterUri);
    }

    let patientsResult;
    let cachedData = get_cached_data(&INSTANCE, user, function_name!(), filterUri);
    if let Some(cache) = cachedData {
        patientsResult = cache;
    } else {
        let ref processId = getUrlQueryValueByKey(
            filterUri,
            &UriQueryKey::PId.to_string()
        ).ok_or_else(|| {
            WeldsError::Other(anyhow::anyhow!("No correct process id found in the query."))
        })?;

        let processViewPivotColumns = fetchDataAsync::<AggregatedPivotColumns>(
            sqlPivotColumnsExpression,
            &[processId],
            connector
        ).await?;

        let ref mut pivotColumns = String::default();
        if !processViewPivotColumns.is_empty() {
            *pivotColumns = processViewPivotColumns.first().unwrap().pivotColumns.clone();
        } else {
            Err(
                WeldsError::Other(
                    anyhow::anyhow!("No correct pivot columns found for the process view.")
                )
            )?;
        }

        let ref mut sqlQuery = sqlTableExpression.format(
            &[&format!("'{}'", processId), elements, pivotColumns]
        );

        patientsResult = get_table_filter_raw_results::<ComplexPatientRow>(
            &INSTANCE,
            #[cfg(feature = "support_cache")] user,
            #[cfg(feature = "support_cache")] function_name!(),
            sqlQuery,
            runFilters,
            filterUri,
            connector
        ).await?;
    }

    if !patientsResult.is_empty() {
        let mut viewByProcess = Entities::Data::ViewByProcessCore::ViewByProcess::default();

        for patient in patientsResult.iter() {
            let mut viewByPatient = Entities::Data::ViewByProcessCore::ViewByPatient::default();
            let mut patientCore = PatientCore::default();
            patientCore.id = Some(patient.patient_id.to_string());
            patientCore.first_name = patient.first_name.clone();
            patientCore.last_name = patient.last_name.clone();
            patientCore.primary_hospital_id = patient.primary_hospital_id.clone();
            patientCore.date_of_birth = serde_json::Value::from(patient.date_of_birth.clone());
            match patient.sex.as_str() {
                "f" => {
                    patientCore.sex = Sex::Female;
                }
                "m" => {
                    patientCore.sex = Sex::Male;
                }
                _ => {
                    patientCore.sex = Sex::Unknown;
                }
            }
            let mut identifiers = Vec::new();
            let ref expression = GetQueryExpression(
                &QueryType::QueryPatientIdentifierListResultData.to_string()
            ).unwrap();
            let patientIdentifiers = fetchDataAsync::<PatientIdentifierListResultData>(
                expression,
                &[patientCore.id.as_ref().unwrap()], // is patient id
                connector
            ).await?;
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
                if field.0.eq(STATIC_COLUMN_LABEL) {
                    continue;
                }

                let s = stripslashes(
                    &field.1.to_string().trim_matches(&['\"'])
                ).unwrap_or_default();
                let ref fieldParseResult = serde_json::from_str::<FieldValue>(&s);
                parseOk = parseOk && fieldParseResult.is_ok();
                if !parseOk {
                    continue;
                }

                let fieldResult = fieldParseResult.as_ref().unwrap();
                let ref formId = fieldResult.formId.to_lowercase();
                let formPos = fieldResult.formPos.as_ref().unwrap().clone();
                if !viewByFormHash.contains_key(formId) {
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
                    field_options: None,
                    child_forms: None,
                };

                let tableCode = field.field_type.to_uppercase().parse::<FilterTableKey>();
                let fieldValue = match tableCode {
                    Ok(FilterTableKey::STR) => {
                        if fieldResult.textvalue.is_some() {
                            serde_json::Value::String(
                                fieldResult.textvalue.as_ref().unwrap().clone()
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
                            let ref dateStr = fieldResult.datevalue.as_ref().unwrap().to_string();
                            let date = match
                                chrono::NaiveDateTime::parse_from_str(dateStr, "%Y-%m-%dT%H:%M:%S")
                            {
                                Ok(date) => date.date(),
                                Err(_) => {
                                    chrono::NaiveDate
                                        ::parse_from_str(dateStr, "%Y-%m-%d")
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
                                fieldResult.numbervalue.as_ref().unwrap().clone()
                            )
                        } else {
                            serde_json::Value::Null
                        }
                    }
                    Ok(FilterTableKey::ENUM) => {
                        if fieldResult.enumvalue.is_some() {
                            serde_json::Value::from(fieldResult.enumvalue.as_ref().unwrap().clone())
                        } else {
                            serde_json::Value::Null
                        }
                    }

                    _ => serde_json::Value::Null,
                };

                field.field_value = fieldValue;
                viewByFormHash.get_mut(formId).unwrap().1.push(field);
            }

            // Convert to Vec, sort by form position, then build the result
            let mut form_vec: Vec<_> = viewByFormHash.into_iter().collect();
            form_vec.sort_by_key(|f| f.1.0.clone());

            let viewByForms = form_vec
                .iter_mut()
                .map(|fv| {
                    fv.1.1.sort_by_key(|f| f.field_order);
                    Entities::Data::ViewByProcessCore::ViewByForm {
                        form_id: fv.0.clone(),
                        fields: fv.1.1.clone(),
                    }
                })
                .collect::<Vec<_>>();
            viewByPatient.fieldsByForms = viewByForms.clone();
            viewByPatient.patient = patientCore.clone();
            viewByProcess.patientsByProcess.push(viewByPatient);
        }

        if !viewByProcess.patientsByProcess.is_empty() {
            repository.molgenDbData.push(Box::new(viewByProcess.clone()));

            return Ok(());
        }
    }

    Err(WeldsError::RowNowFound)
}
