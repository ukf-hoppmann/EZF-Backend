/// API helper module for processing data operations and interactions with plugins and database.
///
/// This module provides functions to handle various data import/export operations, user management,
/// patient data retrieval and persistence, process template management, and form operations.
///
/// # Functions
///
/// ## Import/Export Operations
/// - `processImporter`: Routes dataset or template import requests to the appropriate processor
/// - `processDatasetImporter`: Imports dataset with all related entities (patients, processes, forms, fields)
/// - `processDatasetExporter`: Exports dataset to a specified file path with optional templating
/// - `processProcessesTemplateImporter`: Imports process templates with their associated forms and fields
/// - `processExporter`: Exports process data to a file (currently delegates to dataset exporter)
///
/// ## User Management
/// - `processSystemtUser`: Creates or updates a system user in the database
/// - `processPersistUser`: Persists user data with system user flag and write operation types
/// - `processInitUsergroupsConfiguration`: Initializes user groups configuration from the database
///
/// ## Patient Operations
/// - `processGetPatientCount`: Retrieves the total count of patients, optionally filtered
/// - `processGetPatientList`: Retrieves a list of all patients with optional filtering
/// - `processPersistPatient`: Persists a patient entity (insert or update) to the database
///
/// ## Process/Template Operations
/// - `getProcessListByTemplate`: Retrieves all process templates from configured plugin
/// - `processGetTemplateProcess`: Retrieves a specific process template by ID with associated forms
/// - `processGetProcessById`: Retrieves a process instance by ID with form list
/// - `processGetProcessListByPatientId`: Retrieves all processes associated with a patient
///
/// ## Form Operations
/// - `processGetTemplateForm`: Retrieves a template form with its fields and optional recursive pattern
/// - `processGetFormByFormId`: Retrieves a form instance with fields by form ID
/// - `processGetRecursiveFormByFormId`: Retrieves recursive forms (child forms) for a given form
/// - `processPersistProcessForm`: Persists a form instance with all field values
/// - `processPersistRecursiveProcessForm`: Persists a form with recursive child forms and values
///
/// ## Field Extensions
/// - `processGetFieldExtension`: Retrieves field extensions (unique values/options) for dynamic field rendering
///
/// ## View/Reporting Operations
/// - `processGetViewByProcessIdRowCount`: Gets the row count for a process view with optional filtering
/// - `processGetViewByProcessId`: Retrieves patient data organized by process using pivot table structure
///
/// # Parameters
/// - `username`: The authenticated user performing the operation
/// - `userIdent`: User identifier for authorization and audit purposes
/// - `dbData`: JSON data to be persisted or imported
/// - `path`: File path for import/export operations
/// - `template`: Boolean flag indicating template mode
/// - `includeInactives`: Boolean flag to include inactive records
/// - `recursion_pattern`: Pattern defining recursive form traversal
/// - `query`: Optional query filter for result filtering
///
/// # Returns
/// Most functions return `Result` types containing either success data or `ErrorData` with user and detailed messages.
use anyhow::Result;
use base64::{ engine::general_purpose, Engine };
use serde_json::Value;
use std::path::PathBuf;
use Entities::{
    Data::{
        ConfigMapper::findValue,
        Error::ErrorData,
        FieldExtensions::FieldExtensions,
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

pub(crate) fn processGetFieldExtension(
    userIdent: &str,
    form_id: &str,
    field_id: &str,
    option_names: &str,
    value: Option<&String>,
    process_value_id: Option<&String>
) -> Result<FieldExtensions, ErrorData> {
    let mut returnValue = Err(Entities::Data::Error::ErrorData {
        userMessage: "Not found".to_string(),
        detailedMessage: None,
    });

    let process_value_id_part = match process_value_id {
        Some(id) => id,
        None => &"*".to_string(),
    };

    let value_part = match value {
        Some(v) => &general_purpose::URL_SAFE_NO_PAD.encode(v),
        None => &"*".to_string(),
    };

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFieldExtension.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{};{};{};{};{}:{}",
            userIdent,
            form_id,
            field_id,
            option_names,
            value_part,
            process_value_id_part,
            QueryType::QueryUniqueValuesOptionResultData.to_string()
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
                    let extensionResult = serde_json::from_str::<Vec<FieldExtensions>>(&json);
                    if let Ok(extensions) = extensionResult.as_ref() {
                        if !extensions.is_empty() {
                            returnValue = Ok(extensions.first().unwrap().clone());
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
