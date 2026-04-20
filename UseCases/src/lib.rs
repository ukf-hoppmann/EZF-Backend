//! # EZF-Backend UseCases Library
//!
//! This library provides the core use case logic for the EZF-Backend application, including interfaces for plugins, patient management, protocol handling, and general operation factories.
//!
//! ## Modules
//! - `Interfaces`: Contains trait definitions and interfaces for domain logic and responses.
//! - `Operation`: Defines types and logic for various operations.
//! - `PatientManager`: Manages patient-related operations and data.
//! - `Plugin`: Handles plugin loading, management, and operation handling factories.
//! - `Protocol`: Provides protocol builders and general function definitions.
//! - `Requests`: Handles request types and logic.
//!
//! ## Key Functions
//! - `GetPluginDatabaseConfigPath`: Returns the path to a plugin's database configuration directory.
//! - `ModuleLoader::Load`: Loads a plugin module by name and checks if it is available.
//! - `GeneralFunctionFactory::CreateProtocol`: Factory function to create protocol objects based on a general function and parameters.
//! - `ApplyPatientManager`: Applies a patient manager operation using a protocol and callback handler, returning a response or error.
//!
//! ## SingletonReader
//! Implements a singleton pattern for managing a single instance of the patient manager, ensuring thread-safe access.
//!
//! ## Usage
//! This library is intended to be used as the core logic layer for backend operations, providing extensibility via plugins and protocol-driven workflows.
#![allow(non_snake_case)]

pub mod Interfaces;
pub mod Operation;
pub mod PatientManager;
pub mod Plugin;
pub mod Protocol;
pub mod Requests;

use std::{ io::{ Error, ErrorKind }, path::PathBuf, sync::{ Mutex, OnceLock } };
use Common::Helper::Functions::getPluginRootDir;
use Interfaces::{ IDomain::IDomain, IResponse::IResponse };
use Plugin::Factory::BuildOperationHandling;

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

pub fn GetPluginDatabaseConfigPath(name: &str) -> PathBuf {
    let mut path = PathBuf::from(getPluginRootDir());
    path.push("database");
    path.push(name);
    path
}

pub mod ModuleLoader {
    pub fn Load(name: &'static str) -> bool {
        let plugin_path = Common::Helper::Functions::getPluginRootDir();
        let mut result = crate::Plugin::Factory::load_plugins(plugin_path).is_ok();
        if result {
            let pluginsRef = crate::Plugin::Factory::with_plugin_by_name(name, |plugin| {
                plugin.isLoaded()
            });
            result = pluginsRef.is_some();
        }
        result
    }

    pub fn Unload() -> bool {
        crate::Plugin::Factory::unload_plugins().is_ok()
    }
}

pub mod GeneralFunctionFactory {
    use crate::{
        Operation::KindOfOperation,
        Protocol::{ Builder::{ Protocol, ProtocolBuilder }, GeneralFuncton },
    };
    use Entities::Interfaces::{ KindOfDataAccessType, KindOfRepoType, KindOfUserFunction };

    fn BuildTableRowCountFromDatabase(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::TABLEROWCOUNT,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            params
        ).build()
    }

    fn BuildTableRowCountFromFiles(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::TABLEROWCOUNT,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            params
        ).build()
    }

    fn BuildPatientListFromDatabase(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            params
        ).build()
    }

    fn BuildPatientListFromFiles(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            params
        ).build()
    }

    fn BuildMainConfig(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::CONFIGURATION,
            KindOfRepoType::CONFIGREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            params
        ).build()
    }

    // this is a temporary solution for human genetic department (GKO)
    fn BuildInitUserGroupsConfig(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::CONFIGURATION,
            KindOfRepoType::CONFIGUSERGROUPREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            params
        ).build()
    }

    // this is a temporary solution for human genetic department (GKO)
    fn BuildConfigUserGroups(params: &str, operation: KindOfOperation) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::CONFIGURATION,
            KindOfRepoType::CONFIGUSERGROUPREPO,
            KindOfDataAccessType::FILES,
            operation,
            params
        ).build()
    }

    fn BuildPatientToFile(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::SINGLEPATIENT,
            KindOfRepoType::PERSISTREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Save,
            params
        ).build()
    }

    fn BuildPatientToDatabase(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::SINGLEPATIENT,
            KindOfRepoType::PERSISTREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Save,
            params
        ).build()
    }

    fn BuildUserToFile(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::SINGLEUSER,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Save,
            params
        ).build()
    }

    fn BuildUserToDatabase(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::SINGLEUSER,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Save,
            params
        ).build()
    }

    pub fn CreateProtocol(function: &str, params: &str) -> Protocol {
        let functionEnumResult = function.parse::<GeneralFuncton>();
        if let Ok(functionEnum) = functionEnumResult {
            match functionEnum {
                GeneralFuncton::GetMainConfig => {
                    return BuildMainConfig(params);
                }
                GeneralFuncton::ProcessInitUserGroups => {
                    return BuildInitUserGroupsConfig(params);
                }
                GeneralFuncton::GetConfigUserGroups => {
                    return BuildConfigUserGroups(params, KindOfOperation::Load);
                }
                GeneralFuncton::SetConfigUserGroups => {
                    return BuildConfigUserGroups(params, KindOfOperation::Save);
                }
                GeneralFuncton::GetTableRowCountFromDatabase => {
                    return BuildTableRowCountFromDatabase(params);
                }
                GeneralFuncton::GetTableRowCountFromFiles => {
                    return BuildTableRowCountFromFiles(params);
                }
                GeneralFuncton::GetPatientListFromDatabase => {
                    return BuildPatientListFromDatabase(params);
                }
                GeneralFuncton::GetPatientListFromFiles => {
                    return BuildPatientListFromFiles(params);
                }
                GeneralFuncton::SetPatientToFile => {
                    return BuildPatientToFile(params);
                }
                GeneralFuncton::SetPatientToDatabase => {
                    return BuildPatientToDatabase(params);
                }
                GeneralFuncton::SetUserToFile => {
                    return BuildUserToFile(params);
                }
                GeneralFuncton::SetUserToDatabase => {
                    return BuildUserToDatabase(params);
                }
            }
        }

        unimplemented!()
    }
}

/*
 * This struct represents the singleton reader
 */
struct SingletonReader {
    /*
     * This field represents the inner
     */
    inner: Mutex<PatientManager::PaatientManager>,
}

/*
 * This function returns the instance
 */
fn getInstance() -> &'static SingletonReader {
    static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
    INSTANCE.get_or_init(|| SingletonReader {
        inner: Mutex::new(PatientManager::PaatientManager::default()),
    })
}

/*
 * This function is used to run the sequence manager action
 */
pub fn ApplyPatientManager(
    user: &str,
    database: &str,
    path: Option<&str>,
    protocol: &Protocol::Builder::Protocol,
    callbackHandler: BuildOperationHandling
) -> anyhow::Result<Box<dyn IResponse>, std::io::Error> {
    let s = getInstance();
    let seqManager = s.inner.lock().unwrap();
    let mut domain = seqManager.setup(database, path, protocol, callbackHandler);
    if let Ok(response) = domain.apply(user) {
        return Ok(response);
    }

    Err(Error::from(ErrorKind::PermissionDenied).into())
}
