#![allow(non_snake_case)]

/// Module for managing use cases and operations within the EZF Backend system.
///
/// This library provides functionality for:
/// - Loading and managing plugins dynamically
/// - Building and executing protocols for various patient management operations
/// - Managing patient data through a singleton pattern with thread-safe access
/// - Supporting multiple data sources (database and file-based storage)
///
/// # Modules
///
/// - `Interfaces`: Defines core interfaces for domain and response handling
/// - `Operation`: Enumerates different kinds of operations
/// - `PatientManager`: Manages patient-related operations
/// - `Plugin`: Handles plugin loading and lifecycle management
/// - `Protocol`: Defines protocol builders for operation execution
/// - `Requests`: Contains request-related definitions
///
/// # Main Functions
///
/// - `GetPluginDatabaseConfigPath()`: Resolves the database configuration path for a plugin
/// - `ModuleLoader::Load()`: Dynamically loads plugins by name
/// - `ModuleLoader::Unload()`: Unloads all active plugins
/// - `GeneralFunctionFactory::CreateProtocol()`: Factory method to build protocols from function names
/// - `ApplyPatientManager()`: Executes protocol operations on patient data with user authorization
///
/// # Thread Safety
///
/// The singleton `SingletonReader` ensures thread-safe access to the patient manager
/// through a `Mutex` wrapper and `OnceLock` for lazy initialization.
///
/// # Errors
///
/// Operations may fail due to mutex poisoning, permission denied, or general operation failures.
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
        let mut result = crate::Plugin::Factory::load_plugins(&plugin_path).is_ok();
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

struct SingletonReader {
    inner: Mutex<PatientManager::PaatientManager>,
}

fn getInstance() -> &'static SingletonReader {
    static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
    INSTANCE.get_or_init(|| SingletonReader {
        inner: Mutex::new(PatientManager::PaatientManager::default()),
    })
}

/// Legacy compatibility entry point for protocol-based PatientManager execution.
///
/// New application code must use the domain-specific Application/Infrastructure entry points
/// instead. This function remains available temporarily so the legacy protocol path can be
/// regression-tested until the remaining compatibility surface is retired.
#[deprecated(
    note = "legacy PatientManager protocol path; use the domain-specific Application/Infrastructure APIs instead"
)]
pub fn apply_patient_manager(
    user: &str,
    database: &str,
    path: Option<&str>,
    protocol: &Protocol::Builder::Protocol,
    callback: BuildOperationHandling
) -> anyhow::Result<Box<dyn IResponse>, std::io::Error> {
    let s = getInstance();
    let seq_manager = s.inner
        .lock()
        .map_err(|error| {
            Error::new(ErrorKind::Other, format!("patient manager mutex poisoned: {}", error))
        })?;

    let mut domain = seq_manager.setup(database, path, protocol, &callback);
    domain
        .apply(user)
        .map_err(|error| {
            Error::new(
                ErrorKind::PermissionDenied,
                format!("patient manager operation failed: {}", error)
            ).into()
        })
}
