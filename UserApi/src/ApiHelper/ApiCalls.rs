//! API helper routines that orchestrate plugin-based import/export operations and
//! database-backed patient/user/process persistence and retrieval.
//!
//! # Notes
//! - Most operations follow a common flow:
//!   1. Build function/protocol and serialized parameter payloads.
//!   2. Execute through plugin factory or patient manager.
//!   3. Read repository JSON from the response.
//!   4. Attempt deserialization into success model first, then error model.
//! - `Option<ApiError>` return values indicate:
//!   - `None` => no detected error
//!   - `Some(ApiError)` => operation-specific or configuration error
/// Resolves the configured plugin name for a protocol function identifier.
///
/// Returns `Some(plugin_name)` when a plugin mapping exists, otherwise `None`.
/// This is used to guard plugin execution and produce user-facing configuration
/// errors when a function is not mapped.

/// Imports process/form template structures via the `ProcessTemplateImporter` plugin.
///
/// The payload includes:
/// - caller identity (`username`)
/// - base64-encoded JSON input (`dbData`)
/// - a sequence of database operations required for template persistence
///
/// Returns:
/// - `None` on successful execution (or when no explicit error payload is returned)
/// - `Some(ApiError)` when plugin mapping is missing or an error payload is returned

/// Imports full dataset content (patients, processes, forms, values) via the
/// `DatasetImporter` plugin.
///
/// The payload includes:
/// - caller identity (`username`)
/// - base64-encoded JSON input (`dbData`)
/// - all required insert/update database operations for dataset persistence
///
/// Returns:
/// - `None` on successful execution (or when no explicit error payload is returned)
/// - `Some(ApiError)` when plugin mapping is missing or an error payload is returned

/// Exports dataset content via the `DatasetExporter` plugin.
///
/// Parameters:
/// - `username`: caller identity
/// - `path`: target export path
/// - `template`: whether to export template-only data
///
/// Returns:
/// - `None` on successful execution (or when no explicit error payload is returned)
/// - `Some(ApiError)` when plugin mapping is missing or an error payload is returned

/// Dispatches import handling to either template import or full dataset import.
///
/// - If `isTemplate` is `true`, calls template importer.
/// - Otherwise, calls dataset importer.
///
/// Returns `Option<ApiError>` from the delegated operation.

/// Dispatches export handling to dataset exporter.
///
/// Returns `Option<ApiError>` from the delegated operation.

/// Persists a user as a system user.
///
/// Internally delegates to `processPersistUser` with `isSystemUser = true`.
///
/// Returns:
/// - `Ok(response)` when persistence succeeds
/// - `Err(ApiError)` on protocol/database or response-conversion failure

/// Persists user data through the PatientManager application boundary.
///
/// The JSON payload is deserialized into `UserCore` here. The PatientManager then delegates
/// persistence to its MolgenDB adapter through `DatabaseContracts`. The former `SINGLEUSER`
/// MolgenDB transformation path is no longer used.
///
/// Returns `Ok(())` when the user has been persisted successfully and `Err(ApiError)`
/// when deserialization or database persistence fails.

/// Retrieves patient row count, optionally filtered by query suffix.
///
/// The function delegates to the PatientManager application boundary and its MolgenDB adapter.
///
/// Parameters:
/// - `userIdent`: caller/user identity
/// - `query`: optional additional filter segment
///
/// Returns:
/// - `Ok(count)` when count is successfully retrieved and parsed
/// - `Err(ApiError)` when request/parse fails or no data is found

/// Retrieves a list of patients through the PatientManager application boundary,
/// optionally filtered by the supplied table query.
///
/// Parameters:
/// - `userIdent`: caller/user identity
/// - `query`: optional additional filter segment
///
/// Returns:
/// - `Ok(Vec<PatientCore>)` on successful retrieval
/// - `Err(ApiError)` when the patient source fails or no data is found

/// Retrieves a process (including form list context) by process value ID using plugin execution.
///
/// Uses `GetFormListByProcessId` with parameters:
/// - `processValueId`
/// - include inactive flag
/// - `QueryFormListByProcessIdResultData` query type
///
/// If multiple processes are returned, the first entry is selected.
///
/// Returns:
/// - `Ok(Some(process_id))` when a process is returned with an identifier
/// - `Ok(None)` when the plugin returns no process or no process identifier
/// - `Err(ApiError)` when the plugin call or response parsing fails

/// Persists a patient record and related identifiers.
///
/// Delegates patient persistence to the PatientManager application boundary, whose MolgenDB
/// adapter executes the persistence SQL through `DatabaseContracts`.
///
/// Returns:
/// - `Ok(PatientCore)` when persistence and deserialization succeed
/// - `Err(ApiError)` on serialization, execution, conversion, or missing result
use anyhow::Result;
use base64::{ engine::general_purpose, Engine };
use serde_json::Value;
use FilterContracts::FilterRoot;
use crate::RestApi::query::get_url_query_value_by_key;
use std::path::PathBuf;
use crate::ApiHelper::ApiError::ApiError;
use UseCases::PatientManager::Domain::{PatientCore::PatientCore, UserCore::UserCore};
use PluginContracts::ApiContract::{ PluginEndpointRequest, PluginHttpMethod, PluginPrincipal };
use UseCases::PatientManager::Application::service::PatientManagerService;

pub(crate) fn processPersistUser(
    patient_manager: &PatientManagerService,
    username: &str,
    userAsJson: &str,
    isSystemUser: bool,
    systemuser: &str
) -> Result<(), ApiError> {
    let user = serde_json
        ::from_str::<UserCore>(userAsJson)
        .map_err(|error| ApiError {
            userMessage: "Failed to parse user data.".to_owned(),
            detailedMessage: Some(error.to_string()),
        })?;

    patient_manager
        .persist_user(username, isSystemUser, systemuser, user)
        .map_err(|error| ApiError {
            userMessage: "Failed to persist user.".to_owned(),
            detailedMessage: Some(error.to_string()),
        })
}

fn parse_patient_filter(query: Option<&String>) -> Result<FilterRoot, ApiError> {
    let Some(query) = query else {
        return Ok(FilterRoot::default());
    };

    let Some(encoded) = get_url_query_value_by_key(query, "filter") else {
        return Ok(FilterRoot::default());
    };

    let decoded = general_purpose::STANDARD.decode(encoded).map_err(|_| ApiError {
        userMessage: "Invalid patient filter".to_owned(),
        detailedMessage: Some("Filter query is not valid base64".to_owned()),
    })?;

    serde_json::from_slice::<FilterRoot>(&decoded).map_err(|error| ApiError {
        userMessage: "Invalid patient filter".to_owned(),
        detailedMessage: Some(format!("Filter query JSON is invalid: {error}")),
    })
}

pub(crate) fn processGetPatientCount(
    patient_manager: &PatientManagerService,
    userIdent: &str,
    query: Option<&String>
) -> Result<u32, ApiError> {
    let filter = parse_patient_filter(query)?;
    match patient_manager.get_patient_row_count(userIdent, filter) {
        Ok(count) => Ok(count),
        Err(error) =>
            Err(ApiError {
                userMessage: "Not found".to_string(),
                detailedMessage: Some(error.to_string()),
            }),
    }
}

pub(crate) fn processGetPatientList(
    patient_manager: &PatientManagerService,
    userIdent: &str,
    query: Option<&String>
) -> Result<Vec<PatientCore>, ApiError> {
    let filter = parse_patient_filter(query)?;
    match patient_manager.get_patient_list(userIdent, filter) {
        Ok(patients) => Ok(patients),
        Err(error) =>
            Err(ApiError {
                userMessage: "Not found".to_string(),
                detailedMessage: Some(error.to_string()),
            }),
    }
}

#[derive(serde::Deserialize)]
struct ProcessLookupResult {
    #[serde(rename = "process_id")]
    process_id: Option<String>,
}

pub(crate) fn processGetProcessById(
    userIdent: &str,
    processValueId: &str,
    includeInactives: bool
) -> Result<Option<String>, ApiError> {
    let inner_query = format!(
        "template=false&pid={}&includeInactives={}",
        urlencoding::encode(processValueId),
        includeInactives
    );
    let request = PluginEndpointRequest {
        endpoint_id: "get-process-by-id".to_owned(),
        method: PluginHttpMethod::Get,
        raw_path: "/getProcessById".to_owned(),
        base_path: "/".to_owned(),
        raw_query: Some(format!("query={}", urlencoding::encode(&inner_query))),
        content_type: None,
        body: Vec::new(),
        principal: PluginPrincipal {
            user_id: userIdent.to_owned(),
            username: userIdent.to_owned(),
            given_name: String::new(),
            family_name: String::new(),
            groups: Vec::new(),
            session_id: String::new(),
        },
    };

    match PluginHost::Factory::handle_endpoint(request) {
        Ok(response) if (200..300).contains(&response.status) => {
            match serde_json::from_slice::<Option<ProcessLookupResult>>(&response.body) {
                Ok(Some(process)) => Ok(process.process_id),
                Ok(None) => Ok(None),
                Err(error) =>
                    Err(ApiError {
                        userMessage: "Failed to parse process result.".to_owned(),
                        detailedMessage: Some(error.to_string()),
                    }),
            }
        }
        Ok(response) =>
            Err(ApiError {
                userMessage: "Failed to load process.".to_owned(),
                detailedMessage: Some(
                    format!(
                        "HTTP status {}: {}",
                        response.status,
                        String::from_utf8_lossy(&response.body)
                    )
                ),
            }),
        Err(error) =>
            Err(ApiError {
                userMessage: error.user_message,
                detailedMessage: error.detailed_message,
            }),
    }
}

pub(crate) fn processPersistPatient(
    patient_manager: &PatientManagerService,
    username: &str,
    isNew: bool,
    patient: PatientCore
) -> Result<PatientCore, ApiError> {
    match patient_manager.persist_patient(username, isNew, patient) {
        Ok(patient) =>
            Ok(patient),
        Err(error) =>
            Err(ApiError {
                userMessage: "Failed to persist patient.".to_owned(),
                detailedMessage: Some(error.to_string()),
            }),
    }
}

pub fn processDatasetImporter(username: &str, dbData: &Value, template: bool) -> Option<ApiError> {
    let db_value = general_purpose::STANDARD.encode(dbData.to_string());
    let inner_query = format!("data={}&template={}", urlencoding::encode(&db_value), template);
    let request = PluginEndpointRequest {
        endpoint_id: "import-dataset".to_owned(),
        method: PluginHttpMethod::Post,
        raw_path: "/importDataset".to_owned(),
        base_path: "/".to_owned(),
        raw_query: Some(format!("query={}", urlencoding::encode(&inner_query))),
        content_type: None,
        body: Vec::new(),
        principal: PluginPrincipal {
            user_id: username.to_owned(),
            username: username.to_owned(),
            given_name: String::new(),
            family_name: String::new(),
            groups: Vec::new(),
            session_id: String::new(),
        },
    };

    match PluginHost::Factory::handle_endpoint(request) {
        Ok(response) if (200..300).contains(&response.status) => None,
        Ok(response) => {
            serde_json
                ::from_slice::<ApiError>(&response.body)
                .ok()
                .or_else(||
                    Some(ApiError {
                        userMessage: "Dataset import failed".to_owned(),
                        detailedMessage: Some(String::from_utf8_lossy(&response.body).to_string()),
                    })
                )
        }
        Err(error) =>
            Some(ApiError {
                userMessage: error.user_message,
                detailedMessage: error.detailed_message,
            }),
    }
}

pub fn processDatasetExporter(username: &str, path: &PathBuf, template: bool) -> Option<ApiError> {
    let path_value = path.to_string_lossy();
    let inner_query = format!(
        "path={}&template={}",
        urlencoding::encode(path_value.as_ref()),
        template
    );
    let request = PluginEndpointRequest {
        endpoint_id: "export-dataset".to_owned(),
        method: PluginHttpMethod::Post,
        raw_path: "/exportDataset".to_owned(),
        base_path: "/".to_owned(),
        raw_query: Some(format!("query={}", urlencoding::encode(&inner_query))),
        content_type: None,
        body: Vec::new(),
        principal: PluginPrincipal {
            user_id: username.to_owned(),
            username: username.to_owned(),
            given_name: String::new(),
            family_name: String::new(),
            groups: Vec::new(),
            session_id: String::new(),
        },
    };

    match PluginHost::Factory::handle_endpoint(request) {
        Ok(response) if (200..300).contains(&response.status) => None,
        Ok(response) => {
            serde_json
                ::from_slice::<ApiError>(&response.body)
                .ok()
                .or_else(||
                    Some(ApiError {
                        userMessage: "Dataset export failed".to_owned(),
                        detailedMessage: Some(String::from_utf8_lossy(&response.body).to_string()),
                    })
                )
        }
        Err(error) =>
            Some(ApiError {
                userMessage: error.user_message,
                detailedMessage: error.detailed_message,
            }),
    }
}

pub fn processSystemtUser(
    patient_manager: &PatientManagerService,
    username: &str,
    userAsJson: &str,
    systemuser: &str
) -> Result<(), ApiError> {
    let isSystemUser = true;
    processPersistUser(patient_manager, username, userAsJson, isSystemUser, systemuser)
}
