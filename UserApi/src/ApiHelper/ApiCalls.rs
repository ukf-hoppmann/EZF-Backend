/// Helper functions for API calls related to user, patient, process, and form management.
///
/// This module provides functions to interact with plugins and database operations,
/// including loading datasets, templates, persisting users and patients, retrieving lists,
/// and handling process and form data.
///
/// # Functions
///
/// - `processDatasetLoader`: Loads a dataset for a user and returns an optional error.
/// - `processProcessesTemplateLoader`: Loads a process template for a user and returns an optional error.
/// - `processLoader`: Loads either a dataset or a template based on the `isTemplate` flag.
/// - `processSystemtUser`: Persists a system user to the database.
/// - `processInitUsergroupsConfiguration`: Initializes user group configuration in the database.
/// - `processPersistUser`: Persists a user to the database, with support for system users.
/// - `processGetPatientCount`: Retrieves the row count for a specified table.
/// - `processGetPatientList`: Retrieves a list of patients for a user.
/// - `getProcessListByTemplate`: Retrieves a list of template processes.
/// - `processGetTemplateProcess`: Retrieves a template process by its ID.
/// - `processGetTemplateForm`: Retrieves a template form by process and form ID.
/// - `processGetFormByFormId`: Retrieves a form by process value and form ID.
/// - `processGetProcessById`: Retrieves a process by its value ID.
/// - `processGetProcessListByPatientId`: Retrieves a list of processes for a patient ID.
/// - `processGetViewByProcessIdRowCount`: Retrieves the row count for a view by process ID.
/// - `processGetViewByProcessId`: Retrieves a view by process ID, returning a list of patients.
/// - `processPersistProcessForm`: Persists a process form for a user, patient, and process.
/// - `processPersistPatient`: Persists a patient for a user.
///
/// # Errors
///
/// Many functions return `Result` or `Option<ErrorData>` to indicate possible errors during
/// serialization, plugin application, or database operations.
///
/// # Dependencies
///
/// Relies on entities, infrastructure, and use case modules for data structures and operations.
/// Uses `serde_json` for serialization and `base64` for encoding data.
use anyhow::Result;
use base64::{ engine::general_purpose, Engine };
use serde_json::Value;
use std::{ io::ErrorKind, path::PathBuf };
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
) -> anyhow::Result<Box<dyn IResponse>, String> {
    let isSystemUser = true;
    processPersistUser(username, userAsJson, isSystemUser)
}

pub fn processInitUsergroupsConfiguration(
    username: &str
) -> anyhow::Result<Box<dyn IResponse>, String> {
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
    let response = match responseResult {
        Ok(response) => response,
        Err(_) => {
            return Err(format!("Database -> {}", responseResult.err().unwrap().to_string()));
        }
    };

    Ok(response)
}

pub(crate) fn processPersistUser(
    username: &str,
    userAsJson: &str,
    isSystemUser: bool
) -> anyhow::Result<Box<dyn IResponse>, String> {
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

    let response = match responseResult {
        Ok(response) => response,
        Err(_) => {
            return Err(format!("Database -> {}", responseResult.err().unwrap().to_string()));
        }
    };

    if response.hasRepository() {
        if let Ok(json) = response.getRepository().to_json(true) {
            let conversion = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
            if conversion.is_err() {
                let conversion = serde_json::from_str::<Entities::Data::Error::ErrorData>(&json);
                if conversion.is_ok() {
                    return Err(format!("Database -> {}", conversion.unwrap().userMessage));
                }
            }
        }
    }

    Ok(response)
}

pub(crate) fn processGetPatientCount(userIdent: &str, query: Option<&String>) -> Result<u32> {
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

    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());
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
                let resultData = serde_json::from_str::<ResultData>(&json)?;
                returnValue = Ok(resultData.result.parse::<u32>().unwrap_or_default());
            }
        }
    }

    returnValue
}

pub(crate) fn processGetPatientList(
    userIdent: &str,
    query: Option<&String>
) -> Result<Vec<PatientCore>> {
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

    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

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
                let patientsResult = serde_json::from_str::<Vec<PatientCore>>(&json)?;
                returnValue = Ok(patientsResult);
            }
        }
    }

    returnValue
}

pub(crate) fn getProcessListByTemplate(
    userIdent: &str,
    includeInactives: bool
) -> Result<Vec<Process>> {
    let mut returnValue: Result<Vec<Process>> = Err(
        std::io::Error::from(ErrorKind::NotFound).into()
    );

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
    }

    returnValue
}

pub(crate) fn processGetTemplateProcess(
    userIdent: &str,
    processId: &str,
    includeInactives: bool
) -> Result<Process> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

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
    }

    returnValue
}

pub(crate) fn processGetRecursiveTemplateForm(
    userIdent: &str,
    processId: &str,
    formId: &str,
    parentFormValueId: &str,
    childFormValueId: &str,
    includeInactives: bool,
    recursion_pattern: &str
) -> Result<Vec<Form>> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

    let mainConfig = MainConfigFactory::getConfig();
    let function =
        UseCases::Protocol::ProcessTrackerFuncton::GetRecursiveFormFieldsByFormId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{};*;{};{}:{}:{}:{}:{}:{}",
            userIdent,
            recursion_pattern,
            processId,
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
    }

    returnValue
}

pub(crate) fn processGetTemplateForm(
    userIdent: &str,
    processId: &str,
    formId: &str,
    includeInactives: bool,
    recursion_pattern: &str
) -> Result<Form> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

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
) -> Result<Vec<Form>> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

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
    }

    returnValue
}

pub(crate) fn processGetFormByFormId(
    userIdent: &str,
    processValueId: &str,
    formId: &str,
    includeInactives: bool,
    recursion_pattern: &str
) -> Result<Form> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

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
    }

    returnValue
}

pub(crate) fn processGetProcessById(
    userIdent: &str,
    processValueId: &str,
    includeInactives: bool
) -> Result<Process> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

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
    }

    returnValue
}

pub(crate) fn processGetProcessListByPatientId(
    userIdent: &str,
    patientId: &str
) -> Result<Vec<Process>> {
    let mut returnValue: Result<Vec<Process>> = Err(
        std::io::Error::from(ErrorKind::NotFound).into()
    );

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
    }

    returnValue
}

pub(crate) fn processGetViewByProcessIdRowCount(
    userIdent: &str,
    query: Option<&String>
) -> Result<u32> {
    let filter = match query {
        Some(x) => format!(";{}", x),
        None => String::default(),
    };

    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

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
                    let resultData = serde_json::from_str::<ResultData>(&json)?;
                    returnValue = Ok(resultData.result.parse::<u32>().unwrap_or_default());
                }
            }
        }
    }

    returnValue
}

pub(crate) fn processGetViewByProcessId(
    userIdent: &str,
    query: Option<&String>
) -> Result<Vec<ViewByPatient>> {
    //) -> Result<Vec<ViewByProcess>> { GKO
    let filter = match query {
        Some(x) => format!(";{}", x),
        None => String::default(),
    };

    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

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
                    let resultValue = serde_json::from_str::<Vec<ViewByProcess>>(&json);
                    returnValue = match resultValue {
                        Ok(value) => Ok(value.first().unwrap().patientsByProcess.clone()),
                        //Ok(value) => Ok(value),  GKO
                        Err(e) => Err(std::io::Error::new(ErrorKind::Other, e.to_string()).into()),
                    };
                }
            }
        }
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
) -> anyhow::Result<PersistData, ErrorData> {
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
                        let persistResult = serde_json::from_str::<PersistData>(&json);
                        if let Ok(persistData) = persistResult {
                            return Ok(persistData);
                        } else {
                            if persistResult.is_err() {
                                return Err(Entities::Data::Error::ErrorData {
                                    userMessage: "Failed to parse persisted data.".to_string(),
                                    detailedMessage: Some(persistResult.err().unwrap().to_string()),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    Err(Entities::Data::Error::ErrorData {
        userMessage: "Failed to persist process form.".to_string(),
        detailedMessage: Some(
            "An unknown error occurred while persisting the process form.".to_string()
        ),
    })
}

pub(crate) fn processPersistRecursiveProcessForm(
    username: &str,
    isNew: bool,
    processValueId: &str,
    patientId: &str,
    processId: &str,
    form: &Form
) -> anyhow::Result<PersistData, ErrorData> {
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
                        let persistResult = serde_json::from_str::<PersistData>(&json);
                        if let Ok(persistData) = persistResult {
                            return Ok(persistData);
                        } else {
                            if persistResult.is_err() {
                                return Err(Entities::Data::Error::ErrorData {
                                    userMessage: "Failed to parse persisted data.".to_string(),
                                    detailedMessage: Some(persistResult.err().unwrap().to_string()),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    Err(Entities::Data::Error::ErrorData {
        userMessage: "Failed to persist process form.".to_string(),
        detailedMessage: Some(
            "An unknown error occurred while persisting the process form.".to_string()
        ),
    })
}

pub(crate) fn processPersistPatient(
    username: &str,
    isNew: bool,
    patient: PatientCore
) -> anyhow::Result<PersistData, ErrorData> {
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
                    let persistResult = serde_json::from_str::<PersistData>(&json);
                    if let Ok(persistData) = persistResult {
                        return Ok(persistData);
                    } else {
                        if persistResult.is_err() {
                            return Err(Entities::Data::Error::ErrorData {
                                userMessage: "Failed to parse persisted data.".to_string(),
                                detailedMessage: Some(persistResult.err().unwrap().to_string()),
                            });
                        }
                    }
                }
            }
        }
    }

    Err(Entities::Data::Error::ErrorData {
        userMessage: "Failed to persist patient.".to_string(),
        detailedMessage: Some(
            "An unknown error occurred while persisting the patient.".to_string()
        ),
    })
}
