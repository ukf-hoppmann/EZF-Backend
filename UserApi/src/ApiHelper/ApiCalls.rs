/// Provides a set of helper functions for handling API calls related to user, patient, process, and form management.
///
/// # Overview
///
/// This module contains functions for importing/exporting datasets and templates, persisting and retrieving users, patients, processes, and forms, as well as handling plugin-based operations. The functions interact with plugins and database layers, handling serialization and deserialization of data, error management, and configuration lookups.
///
/// # Functions
///
/// - `processImporter`: Imports either a dataset or a process template based on the `isTemplate` flag.
/// - `processExporter`: Exports a dataset or template to a specified path.
/// - `processSystemtUser`: Persists a system user to the database.
/// - `processInitUsergroupsConfiguration`: Initializes user group configuration in the database.
/// - `processPersistUser`: Persists a user to the database, with support for system users.
/// - `processGetPatientCount`: Retrieves the count of patients matching an optional query.
/// - `processGetPatientList`: Retrieves a list of patients matching an optional query.
/// - `getProcessListByTemplate`: Retrieves a list of process templates, optionally including inactive ones.
/// - `processGetTemplateProcess`: Retrieves a specific process template by ID.
/// - `processGetTemplateForm`: Retrieves a specific form from a process template, with recursion and filtering options.
/// - `processGetRecursiveFormByFormId`: Retrieves forms recursively by form ID, supporting parent/child relationships.
/// - `processGetFormByFormId`: Retrieves a specific form by form ID, with recursion and filtering options.
/// - `processGetProcessById`: Retrieves a process by its value ID.
/// - `processGetProcessListByPatientId`: Retrieves all processes associated with a specific patient.
/// - `processGetViewByProcessIdRowCount`: Retrieves the row count for a process view, with optional filtering.
/// - `processGetViewByProcessId`: Retrieves a list of patients by process view, with optional filtering.
/// - `processPersistProcessForm`: Persists a process form, supporting both new and existing forms.
/// - `processPersistRecursiveProcessForm`: Persists a recursive process form, supporting both new and existing forms.
/// - `processPersistPatient`: Persists a patient, supporting both new and existing patients.
///
/// # Error Handling
///
/// Most functions return a `Result` or `Option` with `ErrorData` to provide detailed error messages and user feedback.
///
/// # Dependencies
///
/// - Relies on plugin infrastructure for extensibility.
/// - Uses serde for JSON serialization/deserialization.
/// - Utilizes base64 encoding for data transmission.
/// - Depends on configuration and entity modules for data structures and lookups.
///
/// # Usage
///
/// These functions are intended to be used by higher-level API handlers to perform core business logic related to user, patient, process, and form management in the backend.
use anyhow::Result;
use base64::{ engine::general_purpose, Engine };
use serde_json::Value;
use std::path::PathBuf;
use Entities::{
    Data::{
        ConfigMapper::findValue,
        Error::ErrorData,
        FormCore::Form,
        PatientCore::PatientCore,
        PersistCore::PersistData,
        ProcessCore::Process,
        Result::ResultData,
        ViewByProcessCore::{ ViewByPatient, ViewByProcess },
    },
    Interfaces::IData::IData,
};
use Infrastructure::{
    BuildOperationHandler,
    Datasource::{ KindOfDatabase, QueryType, WriteToDBType },
    MainSetup::MainConfigFactory,
};
use UseCases::Interfaces::IResponse::IResponse;

fn processDatasetImporter(username: &str, dbData: &Value) -> Option<ErrorData> {
    let result = None;
    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::DatasetImporter.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
            username,
            general_purpose::STANDARD.encode(dbData.to_string()),
            WriteToDBType::InsertPatient.to_string(),
            WriteToDBType::UpdatePatient.to_string(),
            WriteToDBType::InsertPatientIdentifier.to_string(),
            WriteToDBType::UpdatePatientIdentifier.to_string(),
            WriteToDBType::InsertProcess.to_string(),
            WriteToDBType::InsertForm.to_string(),
            WriteToDBType::InsertField.to_string(),
            WriteToDBType::InsertEnumOption.to_string(),
            WriteToDBType::InsertFieldOption.to_string(),
            WriteToDBType::InsertFormField.to_string(),
            WriteToDBType::InsertProcessForms.to_string(),
            WriteToDBType::InsertFormFormFields.to_string(),
            WriteToDBType::UpdateFormFormFields.to_string(),
            WriteToDBType::InsertProcessValues.to_string(),
            WriteToDBType::UpdateProcessValues.to_string(),
            WriteToDBType::InsertFormValues.to_string(),
            WriteToDBType::UpdateFormValues.to_string(),
            WriteToDBType::InsertFormFormValues.to_string(),
            WriteToDBType::UpdateFormFormValues.to_string()
        );

        let response = UseCases::Plugin::Factory::apply_plugin(
            username,
            pluginname,
            None,
            &function,
            &params
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let result = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
                    if result.is_err() {
                        if
                            let Ok(error) =
                                serde_json::from_str::<Entities::Data::Error::ErrorData>(&json)
                        {
                            return Some(error);
                        }
                    }
                }
            }
        }
    } else {
        return Some(Entities::Data::Error::ErrorData {
            userMessage: "Function not configured - contact system administrator please".to_string(),
            detailedMessage: Some(format!("Related function is '{}'", function)),
        });
    }

    result
}

fn processDatasetExporter(username: &str, path: &PathBuf, template: bool) -> Option<ErrorData> {
    let result = None;
    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::DatasetExporter.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!("{};{}:{}", username, template, path.to_string_lossy().to_string());

        let response = UseCases::Plugin::Factory::apply_plugin(
            username,
            pluginname,
            None,
            &function,
            &params
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let result = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
                    if result.is_err() {
                        if
                            let Ok(error) =
                                serde_json::from_str::<Entities::Data::Error::ErrorData>(&json)
                        {
                            return Some(error);
                        }
                    }
                }
            }
        }
    } else {
        return Some(Entities::Data::Error::ErrorData {
            userMessage: "Function not configured - contact system administrator please".to_string(),
            detailedMessage: Some(format!("Related function is '{}'", function)),
        });
    }

    result
}

fn processProcessesTemplateImporter(username: &str, dbData: &Value) -> Option<ErrorData> {
    let result = None;
    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::ProcessTemplateImporter.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
            username,
            general_purpose::STANDARD.encode(dbData.to_string()),
            WriteToDBType::InsertProcess.to_string(),
            WriteToDBType::InsertForm.to_string(),
            WriteToDBType::InsertField.to_string(),
            WriteToDBType::InsertEnumOption.to_string(),
            WriteToDBType::InsertFieldOption.to_string(),
            WriteToDBType::InsertFormField.to_string(),
            WriteToDBType::InsertProcessForms.to_string(),
            WriteToDBType::InsertFormFormFields.to_string(),
            WriteToDBType::UpdateFormFormFields.to_string()
        );

        let response = UseCases::Plugin::Factory::apply_plugin(
            username,
            pluginname,
            None,
            &function,
            &params
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let result = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
                    if result.is_err() {
                        if
                            let Ok(error) =
                                serde_json::from_str::<Entities::Data::Error::ErrorData>(&json)
                        {
                            return Some(error);
                        }
                    }
                }
            }
        }
    } else {
        return Some(Entities::Data::Error::ErrorData {
            userMessage: "Function not configured - contact system administrator please".to_string(),
            detailedMessage: Some(format!("Related function is '{}'", function)),
        });
    }

    result
}

pub fn processImporter(username: &str, dbData: &Value, isTemplate: bool) -> Option<ErrorData> {
    if isTemplate {
        processProcessesTemplateImporter(username, dbData)
    } else {
        processDatasetImporter(username, dbData)
    }
}

pub fn processExporter(username: &str, path: &PathBuf, template: bool) -> Option<ErrorData> {
    processDatasetExporter(username, path, template)
}

pub fn processSystemtUser(
    username: &str,
    userAsJson: &str
) -> Result<Box<dyn IResponse>, ErrorData> {
    let isSystemUser = true;
    processPersistUser(username, userAsJson, isSystemUser)
}

pub fn processInitUsergroupsConfiguration(username: &str) -> Result<Box<dyn IResponse>, ErrorData> {
    let database = KindOfDatabase::MolgenDB.to_string();
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::ProcessInitUserGroups.to_string(),
        &format!("{}|{}", database, QueryType::QueryUserByName.to_string())
    );

    let responseResult = UseCases::ApplyPatientManager(
        username,
        &database,
        None,
        &protocol,
        BuildOperationHandler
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

    Ok(response)
}

pub(crate) fn processPersistUser(
    username: &str,
    userAsJson: &str,
    isSystemUser: bool
) -> Result<Box<dyn IResponse>, ErrorData> {
    let mainConfig = MainConfigFactory::getConfig();
    let database = KindOfDatabase::MolgenDB.to_string();
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::SetUserToDatabase.to_string(),
        &format!(
            "{}|{}",
            database,
            format!(
                "{};{}:{}:{}",
                format!("{}|{}|{}", isSystemUser, mainConfig.systemuser, username),
                general_purpose::STANDARD.encode(userAsJson),
                WriteToDBType::InsertUser.to_string(),
                WriteToDBType::UpdateUser.to_string()
            )
        )
    );

    let responseResult = UseCases::ApplyPatientManager(
        username,
        &database,
        None,
        &protocol,
        BuildOperationHandler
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

    let responseResult = UseCases::ApplyPatientManager(
        userIdent,
        &database,
        None,
        &protocol,
        BuildOperationHandler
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

    let responseResult = UseCases::ApplyPatientManager(
        userIdent,
        &database,
        None,
        &protocol,
        BuildOperationHandler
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

pub(crate) fn getProcessListByTemplate(
    userIdent: &str,
    includeInactives: bool
) -> Result<Vec<Process>, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetTemplateProcessList.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!("*;{}", includeInactives);
        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            pluginname,
            None,
            &function,
            &params
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let patientResult = serde_json::from_str::<Vec<Process>>(&json);
                    if let Ok(processes) = patientResult.as_ref() {
                        returnValue = Ok(processes.clone());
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

pub(crate) fn processGetTemplateProcess(
    userIdent: &str,
    processId: &str,
    includeInactives: bool
) -> Result<Process, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFormListByProcessId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "*;{}:{}:{}",
            processId,
            includeInactives,
            QueryType::QueryFormListByProcessIdResultData.to_string()
        );
        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            pluginname,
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

pub(crate) fn processGetTemplateForm(
    userIdent: &str,
    processId: &str,
    formId: &str,
    includeInactives: bool,
    recursion_pattern: &str
) -> Result<Form, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFormFieldsByFormId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{};*;{};{}:{}:{}:{}",
            userIdent,
            recursion_pattern,
            processId,
            formId,
            includeInactives,
            QueryType::QueryFormListByProcessIdResultData.to_string(),
            QueryType::QueryFieldListResultData.to_string()
        );

        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            pluginname,
            None,
            &function,
            &params
        );

        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let formResult = serde_json::from_str::<Vec<Form>>(&json);
                    if let Ok(form) = formResult.as_ref() {
                        if !form.is_empty() {
                            returnValue = Ok(form.first().unwrap().clone());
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

pub(crate) fn processGetRecursiveFormByFormId(
    userIdent: &str,
    processValueId: &str,
    formId: &str,
    parentFormValueId: &str,
    childFormValueId: &str,
    includeInactives: bool,
    recursion_pattern: &str
) -> Result<Vec<Form>, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let mainConfig = MainConfigFactory::getConfig();
    let function =
        UseCases::Protocol::ProcessTrackerFuncton::GetRecursiveFormFieldsByFormId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{};{};*;{}:{}:{}:{}:{}:{}",
            userIdent,
            recursion_pattern,
            processValueId,
            formId,
            parentFormValueId,
            childFormValueId,
            includeInactives,
            QueryType::QueryFormListByProcessIdResultData.to_string(),
            QueryType::QueryFieldListResultData.to_string()
        );

        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            pluginname,
            None,
            &function,
            &params
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let formResult = serde_json::from_str::<Vec<Form>>(&json);
                    if let Ok(forms) = formResult.as_ref() {
                        if !forms.is_empty() {
                            returnValue = Ok(forms.clone());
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

pub(crate) fn processGetFormByFormId(
    userIdent: &str,
    processValueId: &str,
    formId: &str,
    includeInactives: bool,
    recursion_pattern: &str
) -> Result<Form, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFormFieldsByFormId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{};{};*;{}:{}:{}:{}",
            userIdent,
            recursion_pattern,
            processValueId,
            formId,
            includeInactives,
            QueryType::QueryFormListByProcessIdResultData.to_string(),
            QueryType::QueryFieldListResultData.to_string()
        );

        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            pluginname,
            None,
            &function,
            &params
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let formResult = serde_json::from_str::<Vec<Form>>(&json);
                    if let Ok(form) = formResult.as_ref() {
                        if !form.is_empty() {
                            returnValue = Ok(form.first().unwrap().clone());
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

pub(crate) fn processGetProcessById(
    userIdent: &str,
    processValueId: &str,
    includeInactives: bool
) -> Result<Process, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFormListByProcessId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};*:{}:{}",
            processValueId,
            includeInactives,
            QueryType::QueryFormListByProcessIdResultData.to_string()
        );
        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            pluginname,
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

pub(crate) fn processGetProcessListByPatientId(
    userIdent: &str,
    patientId: &str
) -> Result<Vec<Process>, ErrorData> {
    let mut returnValue: Result<Vec<Process>, ErrorData> = Err(Entities::Data::Error::ErrorData {
        userMessage: "Function not configured - contact system administrator please".to_string(),
        detailedMessage: None,
    });

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetProcessListByPatientId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = patientId;
        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            pluginname,
            None,
            &function,
            params
        );

        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let patientResult = serde_json::from_str::<Vec<Process>>(&json);
                    if let Ok(processes) = patientResult.as_ref() {
                        returnValue = Ok(processes.clone());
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

pub(crate) fn processGetViewByProcessIdRowCount(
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

    let mainConfig = MainConfigFactory::getConfig();
    let function =
        UseCases::Protocol::ProcessTrackerFuncton::GetViewByProcessIdRowCount.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{}{}",
            userIdent,
            QueryType::QueryProcessViewPivotTableCount.to_string(),
            filter
        );
        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            pluginname,
            None,
            &function,
            &params
        );

        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let resultData = (match serde_json::from_str::<ResultData>(&json) {
                        Ok(resultData) => Ok(resultData),
                        Err(e) => {
                            let resultData = Err(Entities::Data::Error::ErrorData {
                                userMessage: "Failed to parse view row count result.".to_string(),
                                detailedMessage: Some(e.to_string()),
                            });
                            resultData
                        }
                    })?;

                    returnValue = Ok(resultData.result.parse::<u32>().unwrap_or_default());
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

pub(crate) fn processGetViewByProcessId(
    userIdent: &str,
    query: Option<&String>
) -> Result<Vec<ViewByPatient>, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let filter = match query {
        Some(x) => format!(";{}", x),
        None => String::default(),
    };

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetViewByProcessId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{};{}{}",
            userIdent,
            QueryType::QueryProcessViewPivotColumns.to_string(),
            QueryType::QueryProcessViewPivotTable.to_string(),
            filter
        );
        let response = UseCases::Plugin::Factory::apply_plugin(
            userIdent,
            pluginname,
            None,
            &function,
            &params
        );

        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let resultValue = (match serde_json::from_str::<Vec<ViewByProcess>>(&json) {
                        Ok(resultData) => Ok(resultData),
                        Err(e) =>
                            Err(Entities::Data::Error::ErrorData {
                                userMessage: "Failed to parse view by process data.".to_string(),
                                detailedMessage: Some(e.to_string()),
                            }),
                    })?;

                    returnValue = Ok(resultValue.first().unwrap().patientsByProcess.clone());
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

pub(crate) fn processPersistProcessForm(
    username: &str,
    isNew: bool,
    processValueId: &str,
    patientId: &str,
    processId: &str,
    form: &Form
) -> Result<PersistData, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Failed to persist process form.".to_string(),
        detailedMessage: Some(
            "An unknown error occurred while persisting the process form.".to_string()
        ),
    });

    if let Ok(formAsJson) = form.to_json() {
        let mainConfig = MainConfigFactory::getConfig();
        let function = UseCases::Protocol::ProcessTrackerFuncton::PersistProcessForm.to_string();

        let pluginnameOption = findValue(&function, &mainConfig.function_modules);
        if let Some(pluginname) = pluginnameOption {
            let params = format!(
                "{};{};{};{};{};{}:{}:{}:{}:{}:{}:{}",
                username,
                isNew,
                processValueId,
                patientId,
                processId,
                general_purpose::STANDARD.encode(formAsJson),
                WriteToDBType::InsertProcessValues.to_string(),
                WriteToDBType::UpdateProcessValues.to_string(),
                WriteToDBType::InsertFormValues.to_string(),
                WriteToDBType::UpdateFormValues.to_string(),
                WriteToDBType::InsertFormFormValues.to_string(),
                WriteToDBType::UpdateFormFormValues.to_string()
            );
            let response = UseCases::Plugin::Factory::apply_plugin(
                username,
                pluginname,
                None,
                &function,
                &params
            );

            if let Ok(response) = response.as_ref() {
                if response.hasRepository() {
                    if let Ok(json) = response.getRepository().to_json(true) {
                        let resultValue = (match serde_json::from_str::<PersistData>(&json) {
                            Ok(resultData) => Ok(resultData),
                            Err(e) =>
                                Err(Entities::Data::Error::ErrorData {
                                    userMessage: "Failed to parse persisted process form data.".to_string(),
                                    detailedMessage: Some(e.to_string()),
                                }),
                        })?;

                        returnValue = Ok(resultValue);
                    }
                }
            }
        } else {
            returnValue = Err(Entities::Data::Error::ErrorData {
                userMessage: "Function not configured - contact system administrator please".to_string(),
                detailedMessage: Some(format!("Related function is '{}'", function)),
            });
        }
    }

    returnValue
}

pub(crate) fn processPersistRecursiveProcessForm(
    username: &str,
    isNew: bool,
    processValueId: &str,
    patientId: &str,
    processId: &str,
    form: &Form
) -> Result<PersistData, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Failed to persist process form.".to_string(),
        detailedMessage: Some(
            "An unknown error occurred while persisting the process form.".to_string()
        ),
    });

    if let Ok(formAsJson) = form.to_json() {
        let mainConfig = MainConfigFactory::getConfig();
        let function =
            UseCases::Protocol::ProcessTrackerFuncton::PersistRecursiveProcessForm.to_string();

        let pluginnameOption = findValue(&function, &mainConfig.function_modules);
        if let Some(pluginname) = pluginnameOption {
            let params = format!(
                "{};{};{};{};{};{}:{}:{}:{}:{}:{}:{}",
                username,
                isNew,
                processValueId,
                patientId,
                processId,
                general_purpose::STANDARD.encode(formAsJson),
                WriteToDBType::InsertProcessValues.to_string(),
                WriteToDBType::UpdateProcessValues.to_string(),
                WriteToDBType::InsertFormValues.to_string(),
                WriteToDBType::UpdateFormValues.to_string(),
                WriteToDBType::InsertFormFormValues.to_string(),
                WriteToDBType::UpdateFormFormValues.to_string()
            );
            let response = UseCases::Plugin::Factory::apply_plugin(
                username,
                pluginname,
                None,
                &function,
                &params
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
        } else {
            returnValue = Err(Entities::Data::Error::ErrorData {
                userMessage: "Function not configured - contact system administrator please".to_string(),
                detailedMessage: Some(format!("Related function is '{}'", function)),
            });
        }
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

        let response = UseCases::ApplyPatientManager(
            username,
            &database,
            None,
            &protocol,
            BuildOperationHandler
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
