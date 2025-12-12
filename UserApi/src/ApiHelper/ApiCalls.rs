/// Helper functions for API calls related to user, patient, process, and form management.
///
/// This module provides concrete implementations for various API endpoints, including:
/// - Loading datasets and process templates
/// - Persisting users and patients
/// - Initializing user group configurations
/// - Querying table row counts
/// - Retrieving patient lists and process lists
/// - Fetching processes and forms by ID
/// - Getting view data by process ID
/// - Persisting process forms and patient data
///
/// The functions interact with plugins and database handlers, encode data as needed,
/// and handle serialization/deserialization of results and errors.
/// Error handling is performed via `anyhow::Result` and custom error types.
///
use anyhow::Result;
use base64::{engine::general_purpose, Engine};
use serde_json::Value;
use std::io::ErrorKind;
use Entities::{
    Data::{
        ConfigMapper::findValue,
        Error::ErrorData,
        FormCore::Form,
        PatientCore::PatientCore,
        PersistCore::PersistData,
        ProcessCore::Process,
        Result::ResultData,
        ViewByProcessCore::{ViewByPatient, ViewByProcess},
    },
    Interfaces::IData::IData,
};
use Infrastructure::{
    BuildOperationHandler,
    Datasource::{KindOfDatabase, QueryType, WriteToDBType},
    MainSetup::MainConfigFactory,
};
use UseCases::Interfaces::IResponse::IResponse;

fn processDatasetLoader(username: &str, dbData: &Value) -> Option<ErrorData> {
    let result = None;
    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::DatasetLoader.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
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
            WriteToDBType::InsertFormField.to_string(),
            WriteToDBType::InsertProcessForms.to_string(),
            WriteToDBType::InsertProcessValues.to_string(),
            WriteToDBType::UpdateProcessValues.to_string(),
            WriteToDBType::InsertFormValues.to_string(),
            WriteToDBType::UpdateFormValues.to_string(),
        );

        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let result = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
                    if result.is_err() {
                        if let Ok(error) =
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

fn processProcessesTemplateLoader(username: &str, dbData: &Value) -> Option<ErrorData> {
    let result = None;
    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::ProcessTemplateLoader.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{}:{}:{}:{}:{}:{}:{}",
            username,
            general_purpose::STANDARD.encode(dbData.to_string()),
            WriteToDBType::InsertProcess.to_string(),
            WriteToDBType::InsertForm.to_string(),
            WriteToDBType::InsertField.to_string(),
            WriteToDBType::InsertEnumOption.to_string(),
            WriteToDBType::InsertFormField.to_string(),
            WriteToDBType::InsertProcessForms.to_string(),
        );

        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let result = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
                    if result.is_err() {
                        if let Ok(error) =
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

pub fn processLoader(username: &str, dbData: &Value, isTemplate: bool) -> Option<ErrorData> {
    if isTemplate {
        processProcessesTemplateLoader(username, dbData)
    } else {
        processDatasetLoader(username, dbData)
    }
}

pub fn processSystemtUser(
    username: &str,
    userAsJson: &str,
) -> anyhow::Result<Box<dyn IResponse>, String> {
    let isSystemUser = true;
    processPersistUser(username, userAsJson, isSystemUser)
}

pub fn processInitUsergroupsConfiguration() -> anyhow::Result<Box<dyn IResponse>, String> {
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::ProcessInitUserGroups.to_string(),
        &format!(
            "{}|{}",
            KindOfDatabase::MolgenDB.to_string(),
            QueryType::QueryUserByName.to_string()
        ),
    );

    let responseResult = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
    let response = match responseResult {
        Ok(response) => response,
        Err(_) => {
            return Err(format!(
                "Database -> {}",
                responseResult.err().unwrap().to_string()
            ));
        }
    };

    Ok(response)
}

pub(crate) fn processPersistUser(
    username: &str,
    userAsJson: &str,
    isSystemUser: bool,
) -> anyhow::Result<Box<dyn IResponse>, String> {
    let mainConfig = MainConfigFactory::getConfig();
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::SetUserToDatabase.to_string(),
        &format!(
            "{}|{}",
            KindOfDatabase::MolgenDB.to_string(),
            format!(
                "{};{}:{}:{}",
                format!("{}|{}|{}", isSystemUser, mainConfig.systemuser, username),
                general_purpose::STANDARD.encode(userAsJson),
                WriteToDBType::InsertUser.to_string(),
                WriteToDBType::UpdateUser.to_string(),
            )
        ),
    );

    let responseResult = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
    let response = match responseResult {
        Ok(response) => response,
        Err(_) => {
            return Err(format!(
                "Database -> {}",
                responseResult.err().unwrap().to_string()
            ));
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

pub(crate) fn processGetTableCount(userIdent: &str, query: Option<&String>) -> Result<u32> {
    let filter = match query {
        Some(x) => format!(";{}", x),
        None => String::default(),
    };

    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::GetTableRowCountFromDatabase.to_string(),
        &format!(
            "{}|{}",
            KindOfDatabase::MolgenDB.to_string(),
            format!(
                "{};{}{}",
                userIdent,
                QueryType::QueryTableRowCountResultData.to_string(),
                filter
            )
        ),
    );

    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());
    let responseResult = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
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

/*
    This function is used to process the get patient list from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetPatientList(
    userIdent: &str,
    query: Option<&String>,
) -> Result<Vec<PatientCore>> {
    let filter = match query {
        Some(x) => format!(";{}", x),
        None => String::default(),
    };

    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::GetPatientListFromDatabase.to_string(),
        &format!(
            "{}|{}",
            KindOfDatabase::MolgenDB.to_string(),
            format!(
                "{};{}{}",
                userIdent,
                QueryType::QueryPatientIdentifierListResultData.to_string(),
                filter,
            )
        ),
    );

    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());
    let responseResult = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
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

/*
    This function is used to process the get process template list from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn getProcessListByTemplate() -> Result<Vec<Process>> {
    let mut returnValue: Result<Vec<Process>> =
        Err(std::io::Error::from(ErrorKind::NotFound).into());

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetTemplateProcessList.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = "*".to_string();
        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);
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

/*
    This function is used to process the get process by process id from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetTemplateProcess(processId: &str) -> Result<Process> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFormListByProcessId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "*;{}:{}",
            processId,
            QueryType::QueryFormListResultData.to_string(),
        );
        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);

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

/*
    This function is used to process the get form by form id from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetTemplateForm(processId: &str, formId: &str) -> Result<Form> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFormFieldsByFormId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "*;{};{}:{}:{}",
            processId,
            formId,
            QueryType::QueryFormListResultData.to_string(),
            QueryType::QueryFieldListResultData.to_string(),
        );

        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);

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

/*
    This function is used to process the get form by form id from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetFormByFormId(processValueId: &str, formId: &str) -> Result<Form> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFormFieldsByFormId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};*;{}:{}:{}",
            processValueId,
            formId,
            QueryType::QueryFormListResultData.to_string(),
            QueryType::QueryFieldListResultData.to_string(),
        );

        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);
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

/*
    This function is used to process the get process by process id from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetProcessById(processValueId: &str) -> Result<Process> {
    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetFormListByProcessId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};*:{}",
            processValueId,
            QueryType::QueryFormListResultData.to_string(),
        );
        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);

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

/*
    This function is used to process the get process list by patient id from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetProcessListByPatientId(patientId: &str) -> Result<Vec<Process>> {
    let mut returnValue: Result<Vec<Process>> =
        Err(std::io::Error::from(ErrorKind::NotFound).into());

    let mainConfig = MainConfigFactory::getConfig();
    let function = UseCases::Protocol::ProcessTrackerFuncton::GetProcessListByPatientId.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = patientId;
        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, params);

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
    query: Option<&String>,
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
            QueryType::QueryProcessValueIdsByProcessIdResultData.to_string(),
            filter
        );
        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);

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
    query: Option<&String>,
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
            "{};{}{}",
            userIdent,
            QueryType::QueryProcessValueIdsByProcessIdResultData.to_string(),
            filter
        );
        let response = UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);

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

/*
    This function is used to process the persist process form from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processPersistProcessForm(
    username: &str,
    isNew: bool,
    processValueId: &str,
    patientId: &str,
    processId: &str,
    form: Form,
) -> anyhow::Result<PersistData, ErrorData> {
    if let Ok(formAsJson) = form.to_json() {
        let mainConfig = MainConfigFactory::getConfig();
        let function = UseCases::Protocol::ProcessTrackerFuncton::PersistProcessForm.to_string();

        let pluginnameOption = findValue(&function, &mainConfig.function_modules);
        if let Some(pluginname) = pluginnameOption {
            let params = format!(
                "{};{};{};{};{};{}:{}:{}:{}:{}",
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
            );
            let response =
                UseCases::Plugin::Factory::ApplyPlugin(pluginname, None, &function, &params);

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
            "An unknown error occurred while persisting the process form.".to_string(),
        ),
    })
}

pub(crate) fn processPersistPatient(
    username: &str,
    isNew: bool,
    patient: PatientCore,
) -> anyhow::Result<PersistData, ErrorData> {
    if let Ok(patientAsJson) = patient.to_json() {
        let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
            &UseCases::Protocol::GeneralFuncton::SetPatientToDatabase.to_string(),
            &format!(
                "{}|{}",
                KindOfDatabase::MolgenDB.to_string(),
                format!(
                    "{};{};{}:{}:{}:{}:{}",
                    username,
                    isNew,
                    general_purpose::STANDARD.encode(patientAsJson),
                    WriteToDBType::InsertPatient.to_string(),
                    WriteToDBType::UpdatePatient.to_string(),
                    WriteToDBType::InsertPatientIdentifier.to_string(),
                    WriteToDBType::UpdatePatientIdentifier.to_string(),
                )
            ),
        );

        let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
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
            "An unknown error occurred while persisting the patient.".to_string(),
        ),
    })
}
