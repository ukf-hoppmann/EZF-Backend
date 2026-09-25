//! API helper routines that orchestrate plugin-based import/export operations and
//! database-backed patient/user/process persistence and retrieval.
//!
//! # Notes
//! - Most operations follow a common flow:
//!   1. Build function/protocol and serialized parameter payloads.
//!   2. Execute through plugin factory or patient manager.
//!   3. Read repository JSON from the response.
//!   4. Attempt deserialization into success model first, then error model.
//! - `Option<ErrorData>` return values indicate:
//!   - `None` => no detected error
//!   - `Some(ErrorData)` => operation-specific or configuration error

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
/// - a sequence of `WriteToDBType` operations required for template persistence
///
/// Returns:
/// - `None` on successful execution (or when no explicit error payload is returned)
/// - `Some(ErrorData)` when plugin mapping is missing or an error payload is returned

/// Imports full dataset content (patients, processes, forms, values) via the
/// `DatasetImporter` plugin.
///
/// The payload includes:
/// - caller identity (`username`)
/// - base64-encoded JSON input (`dbData`)
/// - all required insert/update `WriteToDBType` operations for dataset persistence
///
/// Returns:
/// - `None` on successful execution (or when no explicit error payload is returned)
/// - `Some(ErrorData)` when plugin mapping is missing or an error payload is returned

/// Exports dataset content via the `DatasetExporter` plugin.
///
/// Parameters:
/// - `username`: caller identity
/// - `path`: target export path
/// - `template`: whether to export template-only data
///
/// Returns:
/// - `None` on successful execution (or when no explicit error payload is returned)
/// - `Some(ErrorData)` when plugin mapping is missing or an error payload is returned

/// Dispatches import handling to either template import or full dataset import.
///
/// - If `isTemplate` is `true`, calls template importer.
/// - Otherwise, calls dataset importer.
///
/// Returns `Option<ErrorData>` from the delegated operation.

/// Dispatches export handling to dataset exporter.
///
/// Returns `Option<ErrorData>` from the delegated operation.

/// Persists a user as a system user.
///
/// Internally delegates to `processPersistUser` with `isSystemUser = true`.
///
/// Returns:
/// - `Ok(response)` when persistence succeeds
/// - `Err(ErrorData)` on protocol/database or response-conversion failure

/// Persists user data through the patient manager protocol.
///
/// Builds a `SetUserToDatabase` protocol payload with:
/// - system-user context (`isSystemUser`, `systemuser`, `username`)
/// - base64-encoded user JSON
/// - insert/update write operations
///
/// Validates repository payload as either `ResultData` (success) or `ErrorData`
/// (failure), mapping errors into `Err(ErrorData)`.
///
/// Returns:
/// - `Ok(Box<dyn IResponse>)` on success
/// - `Err(ErrorData)` on execution, conversion, or database-reported failure

/// Retrieves patient row count, optionally filtered by query suffix.
///
/// The function issues a `GetTableRowCountFromDatabase` request with
/// `QueryPatientRowCountResultData`.
///
/// Parameters:
/// - `userIdent`: caller/user identity
/// - `query`: optional additional filter segment
///
/// Returns:
/// - `Ok(count)` when count is successfully retrieved and parsed
/// - `Err(ErrorData)` when request/parse fails or no data is found

/// Retrieves a list of patients, optionally filtered by query suffix.
///
/// The function issues a `GetPatientListFromDatabase` request with
/// `QueryPatientRowResultData`.
///
/// Parameters:
/// - `userIdent`: caller/user identity
/// - `query`: optional additional filter segment
///
/// Returns:
/// - `Ok(Vec<PatientCore>)` on successful retrieval and deserialization
/// - `Err(ErrorData)` when request/parse fails or no data is found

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
/// - `Ok(Process)` when at least one process is returned
/// - `Err(ErrorData)` when plugin is not configured or no result is resolved

/// Persists a patient record and related identifiers.
///
/// Builds a `SetPatientToDatabase` protocol payload containing:
/// - caller username
/// - create/update mode (`isNew`)
/// - base64-encoded patient JSON
/// - patient and identifier insert/update write operations
///
/// Returns:
/// - `Ok(PersistData)` when persistence and deserialization succeed
/// - `Err(ErrorData)` on serialization, execution, conversion, or missing result
use anyhow::Result;
use base64::{ engine::general_purpose, Engine };
use serde_json::Value;
use std::path::PathBuf;
use Entities::{
    Data::{
        Error::ErrorData,
        PatientCore::PatientCore,
        PersistCore::PersistData,
        ProcessCore::Process,
        Result::ResultData,
    },
    Interfaces::IData::IData,
};
use Infrastructure::{ Datasource::{ KindOfDatabase, QueryType, WriteToDBType } };
use UseCases::Interfaces::IResponse::IResponse;
use UseCases::Plugin::ApiContract::{ PluginEndpointRequest, PluginHttpMethod, PluginPrincipal };

fn plugin_for_function(function: &str) -> Option<String> {
    UseCases::Plugin::Factory::plugin_catalog().plugin_for_function(function).map(str::to_owned)
}

// fn processProcessesTemplateImporter(username: &str, dbData: &Value) -> Option<ErrorData> {
//     let result = None;
//     let function = UseCases::Protocol::ProcessTrackerFuncton::ProcessTemplateImporter.to_string();

//     let pluginnameOption = plugin_for_function(&function);
//     if let Some(plugin_name) = pluginnameOption.as_ref() {
//         let params = format!(
//             "{};{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
//             username,
//             general_purpose::STANDARD.encode(dbData.to_string()),
//             WriteToDBType::InsertProcess.to_string(),
//             WriteToDBType::InsertForm.to_string(),
//             WriteToDBType::InsertField.to_string(),
//             WriteToDBType::InsertEnumOption.to_string(),
//             WriteToDBType::InsertFieldOption.to_string(),
//             WriteToDBType::InsertFormField.to_string(),
//             WriteToDBType::InsertProcessForms.to_string(),
//             WriteToDBType::InsertFormFormFields.to_string(),
//             WriteToDBType::UpdateFormFormFields.to_string()
//         );

//         let response = UseCases::Plugin::Factory::apply_plugin(
//             username,
//             plugin_name,
//             None,
//             &function,
//             &params
//         );
//         if let Ok(response) = response.as_ref() {
//             if response.hasRepository() {
//                 if let Ok(json) = response.getRepository().to_json(true) {
//                     let result = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
//                     if result.is_err() {
//                         if
//                             let Ok(error) =
//                                 serde_json::from_str::<Entities::Data::Error::ErrorData>(&json)
//                         {
//                             return Some(error);
//                         }
//                     }
//                 }
//             }
//         }
//     } else {
//         return Some(Entities::Data::Error::ErrorData {
//             userMessage: "Function not configured - contact system administrator please".to_string(),
//             detailedMessage: Some(format!("Related function is '{}'", function)),
//         });
//     }

//     result
// }

// fn processDatasetImporter(username: &str, dbData: &Value) -> Option<ErrorData> {
//     let result = None;
//     let function = UseCases::Protocol::ProcessTrackerFuncton::DatasetImporter.to_string();

//     let pluginnameOption = plugin_for_function(&function);
//     if let Some(plugin_name) = pluginnameOption.as_ref() {
//         let params = format!(
//             "{};{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
//             username,
//             general_purpose::STANDARD.encode(dbData.to_string()),
//             WriteToDBType::InsertPatient.to_string(),
//             WriteToDBType::UpdatePatient.to_string(),
//             WriteToDBType::InsertPatientIdentifier.to_string(),
//             WriteToDBType::UpdatePatientIdentifier.to_string(),
//             WriteToDBType::InsertProcess.to_string(),
//             WriteToDBType::InsertForm.to_string(),
//             WriteToDBType::InsertField.to_string(),
//             WriteToDBType::InsertEnumOption.to_string(),
//             WriteToDBType::InsertFieldOption.to_string(),
//             WriteToDBType::InsertFormField.to_string(),
//             WriteToDBType::InsertProcessForms.to_string(),
//             WriteToDBType::InsertFormFormFields.to_string(),
//             WriteToDBType::UpdateFormFormFields.to_string(),
//             WriteToDBType::InsertProcessValues.to_string(),
//             WriteToDBType::UpdateProcessValues.to_string(),
//             WriteToDBType::InsertFormValues.to_string(),
//             WriteToDBType::UpdateFormValues.to_string(),
//             WriteToDBType::InsertFormFormValues.to_string(),
//             WriteToDBType::UpdateFormFormValues.to_string()
//         );

//         let response = UseCases::Plugin::Factory::apply_plugin(
//             username,
//             plugin_name,
//             None,
//             &function,
//             &params
//         );
//         if let Ok(response) = response.as_ref() {
//             if response.hasRepository() {
//                 if let Ok(json) = response.getRepository().to_json(true) {
//                     let result = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
//                     if result.is_err() {
//                         if
//                             let Ok(error) =
//                                 serde_json::from_str::<Entities::Data::Error::ErrorData>(&json)
//                         {
//                             return Some(error);
//                         }
//                     }
//                 }
//             }
//         }
//     } else {
//         return Some(Entities::Data::Error::ErrorData {
//             userMessage: "Function not configured - contact system administrator please".to_string(),
//             detailedMessage: Some(format!("Related function is '{}'", function)),
//         });
//     }

//     result
// }

fn processDatasetImporter(username: &str, dbData: &Value, template: bool) -> Option<ErrorData> {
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

    match UseCases::Plugin::Factory::handle_endpoint("ProcessTracker", request) {
        Ok(response) if (200..300).contains(&response.status) => None,
        Ok(response) => {
            serde_json
                ::from_slice::<ErrorData>(&response.body)
                .ok()
                .or_else(||
                    Some(ErrorData {
                        userMessage: "Dataset import failed".to_owned(),
                        detailedMessage: Some(String::from_utf8_lossy(&response.body).to_string()),
                    })
                )
        }
        Err(error) =>
            Some(ErrorData {
                userMessage: error.user_message,
                detailedMessage: error.detailed_message,
            }),
    }
}

fn processDatasetExporter(username: &str, path: &PathBuf, template: bool) -> Option<ErrorData> {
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

    match UseCases::Plugin::Factory::handle_endpoint("ProcessTracker", request) {
        Ok(response) if (200..300).contains(&response.status) => None,
        Ok(response) => {
            serde_json
                ::from_slice::<ErrorData>(&response.body)
                .ok()
                .or_else(||
                    Some(ErrorData {
                        userMessage: "Dataset export failed".to_owned(),
                        detailedMessage: Some(String::from_utf8_lossy(&response.body).to_string()),
                    })
                )
        }
        Err(error) =>
            Some(ErrorData {
                userMessage: error.user_message,
                detailedMessage: error.detailed_message,
            }),
    }
}

// pub fn processImporter(username: &str, dbData: &Value, isTemplate: bool) -> Option<ErrorData> {
//     if isTemplate {
//         processProcessesTemplateImporter(username, dbData)
//     } else {
//         processDatasetImporter(username, dbData)
//     }
// }

pub fn processImporter(username: &str, dbData: &Value, template: bool) -> Option<ErrorData> {
    processDatasetImporter(username, dbData, template)
}

pub fn processExporter(username: &str, path: &PathBuf, template: bool) -> Option<ErrorData> {
    processDatasetExporter(username, path, template)
}

pub fn processSystemtUser(
    username: &str,
    userAsJson: &str,
    systemuser: &str
) -> Result<Box<dyn IResponse>, ErrorData> {
    let isSystemUser = true;
    processPersistUser(username, userAsJson, isSystemUser, systemuser)
}

pub(crate) fn processPersistUser(
    username: &str,
    userAsJson: &str,
    isSystemUser: bool,
    systemuser: &str
) -> Result<Box<dyn IResponse>, ErrorData> {
    let database = KindOfDatabase::MolgenDB.to_string();
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::SetUserToDatabase.to_string(),
        &format!(
            "{}|{}",
            database,
            format!(
                "{};{}:{}:{}",
                format!("{}|{}|{}", isSystemUser, systemuser, username),
                general_purpose::STANDARD.encode(userAsJson),
                WriteToDBType::InsertUser.to_string(),
                WriteToDBType::UpdateUser.to_string()
            )
        )
    );

    let callback =
        Infrastructure::BuildOperationHandler as UseCases::Plugin::Factory::BuildOperationHandling;

    let responseResult = UseCases::apply_patient_manager(
        username,
        &database,
        None,
        &protocol,
        callback
    );

    let response = (match responseResult {
        Ok(response) => Ok(response),
        Err(e) => {
            let err = Err(Entities::Data::Error::ErrorData {
                userMessage: format!("Database -> {}", e.to_string()),
                detailedMessage: None,
            });
            err
        }
    })?;

    if response.hasRepository() {
        if let Ok(json) = response.getRepository().to_json(true) {
            let conversion = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
            if conversion.is_err() {
                let conversion = serde_json::from_str::<Entities::Data::Error::ErrorData>(&json);
                if conversion.is_ok() {
                    return Err(Entities::Data::Error::ErrorData {
                        userMessage: format!("Database -> {}", conversion.unwrap().userMessage),
                        detailedMessage: None,
                    });
                }
            }
        }
    }

    Ok(response)
}

pub(crate) fn processGetPatientCount(
    userIdent: &str,
    query: Option<&String>
) -> Result<u32, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let filter = match query {
        Some(x) => format!(";{}", x),
        None => String::default(),
    };

    let database = KindOfDatabase::MolgenDB.to_string();
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::GetTableRowCountFromDatabase.to_string(),
        &format!(
            "{}|{}",
            database,
            format!(
                "{};{}{}",
                userIdent,
                QueryType::QueryPatientRowCountResultData.to_string(),
                filter
            )
        )
    );

    let callback =
        Infrastructure::BuildOperationHandler as UseCases::Plugin::Factory::BuildOperationHandling;

    let responseResult = UseCases::apply_patient_manager(
        userIdent,
        &database,
        None,
        &protocol,
        callback
    );

    if let Ok(response) = responseResult.as_ref() {
        if response.hasRepository() {
            if let Ok(json) = response.getRepository().to_json(true) {
                let resultData = (match serde_json::from_str::<ResultData>(&json) {
                    Ok(resultData) => Ok(resultData),
                    Err(e) => {
                        let resultData = Err(Entities::Data::Error::ErrorData {
                            userMessage: "Failed to parse patient row count result.".to_string(),
                            detailedMessage: Some(e.to_string()),
                        });
                        resultData
                    }
                })?;

                returnValue = Ok(resultData.result.parse::<u32>().unwrap_or_default());
            }
        }
    }

    returnValue
}

pub(crate) fn processGetPatientList(
    userIdent: &str,
    query: Option<&String>
) -> Result<Vec<PatientCore>, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let filter = match query {
        Some(x) => format!(";{}", x),
        None => String::default(),
    };

    let database = KindOfDatabase::MolgenDB.to_string();
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::GetPatientListFromDatabase.to_string(),
        &format!(
            "{}|{}",
            database,
            format!("{};{}{}", userIdent, QueryType::QueryPatientRowResultData.to_string(), filter)
        )
    );

    let callback =
        Infrastructure::BuildOperationHandler as UseCases::Plugin::Factory::BuildOperationHandling;

    let responseResult = UseCases::apply_patient_manager(
        userIdent,
        &database,
        None,
        &protocol,
        callback
    );
    if let Ok(response) = responseResult.as_ref() {
        if response.hasRepository() {
            if let Ok(json) = response.getRepository().to_json(true) {
                let resultData = (match serde_json::from_str::<Vec<PatientCore>>(&json) {
                    Ok(resultData) => Ok(resultData),
                    Err(e) => {
                        let resultData = Err(Entities::Data::Error::ErrorData {
                            userMessage: "Failed to parse patient row count result.".to_string(),
                            detailedMessage: Some(e.to_string()),
                        });
                        resultData
                    }
                })?;

                returnValue = Ok(resultData);
            }
        }
    }

    returnValue
}

pub(crate) fn processGetProcessById(
    userIdent: &str,
    processValueId: &str,
    includeInactives: bool
) -> Result<Process, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFormListByProcessId.to_string();

    let pluginnameOption = plugin_for_function(&function);
    if let Some(plugin_name) = pluginnameOption.as_ref() {
        let params = format!(
            "{};*:{}:{}",
            processValueId,
            includeInactives,
            QueryType::QueryFormListByProcessIdResultData.to_string()
        );
        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            plugin_name,
            None,
            &function,
            &params
        );

        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let processResult = serde_json::from_str::<Vec<Process>>(&json);
                    if let Ok(processes) = processResult.as_ref() {
                        if processes.len() > 0 {
                            returnValue = Ok(processes[0].clone());
                        }
                    }
                }
            }
        }
    } else {
        returnValue = Err(Entities::Data::Error::ErrorData {
            userMessage: "Function not configured - contact system administrator please".to_string(),
            detailedMessage: Some(format!("Related function is '{}'", function)),
        });
    }

    returnValue
}

pub(crate) fn processPersistPatient(
    username: &str,
    isNew: bool,
    patient: PatientCore
) -> Result<PersistData, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Failed to persist patient.".to_string(),
        detailedMessage: Some(
            "An unknown error occurred while persisting the patient.".to_string()
        ),
    });

    if let Ok(patientAsJson) = patient.to_json() {
        let database = KindOfDatabase::MolgenDB.to_string();
        let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
            &UseCases::Protocol::GeneralFuncton::SetPatientToDatabase.to_string(),
            &format!(
                "{}|{}",
                database,
                format!(
                    "{};{};{}:{}:{}:{}:{}",
                    username,
                    isNew,
                    general_purpose::STANDARD.encode(patientAsJson),
                    WriteToDBType::InsertPatient.to_string(),
                    WriteToDBType::UpdatePatient.to_string(),
                    WriteToDBType::InsertPatientIdentifier.to_string(),
                    WriteToDBType::UpdatePatientIdentifier.to_string()
                )
            )
        );

        let callback =
            Infrastructure::BuildOperationHandler as UseCases::Plugin::Factory::BuildOperationHandling;

        let response = UseCases::apply_patient_manager(
            username,
            &database,
            None,
            &protocol,
            callback
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let resultValue = (match serde_json::from_str::<PersistData>(&json) {
                        Ok(resultData) => Ok(resultData),
                        Err(e) =>
                            Err(Entities::Data::Error::ErrorData {
                                userMessage: "Failed to parse persisted recursive process form data.".to_string(),
                                detailedMessage: Some(e.to_string()),
                            }),
                    })?;

                    returnValue = Ok(resultValue);
                }
            }
        }
    }

    returnValue
}
