#![allow(non_snake_case)]

pub mod Interfaces;
pub mod Operation;
pub mod PatientManager;
pub mod Plugin;
pub mod Protocol;
pub mod Requests;

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

use std::{
    io::{Error, ErrorKind},
    path::PathBuf,
    sync::{Mutex, OnceLock},
};
use Common::Helper::Functions::getPluginRootDir;
use Interfaces::{IDomain::IDomain, IResponse::IResponse};
use Plugin::Factory::BuildOperationHandling;

pub fn GetPluginDatabaseConfigPath(name: &str) -> PathBuf {
    let mut path = PathBuf::from(getPluginRootDir());
    path.push("database");
    path.push(name);
    path
}

pub mod ModuleLoader {
    pub fn Load(name: &'static str) -> bool {
        let pluginpath = Common::Helper::Functions::getPluginRootDir();
        let result = crate::Plugin::Factory::LoadPlugins(pluginpath);
        if result {
            let pluginsRef = crate::Plugin::Factory::FetchPluginByName(name);
            return pluginsRef.is_some();
        }

        false
    }
}

pub mod GeneralFunctionFactory {
    use crate::{
        Operation::KindOfOperation,
        Protocol::{
            Builder::{Protocol, ProtocolBuilder},
            GeneralFuncton,
        },
    };
    use Entities::Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction};

    fn BuildPatientListFromDatabase(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            params,
        )
        .build()
    }

    fn BuildPatientListFromFiles(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            params,
        )
        .build()
    }

    fn BuildMainConfig(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::CONFIGURATION,
            KindOfRepoType::CONFIGREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            params,
        )
        .build()
    }

    fn BuildPatientToFile(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::SINGLEPATIENT,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Save,
            params,
        )
        .build()
    }

    fn BuildPatientToDatabase(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::SINGLEPATIENT,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Save,
            params,
        )
        .build()
    }

    fn BuildUserToFile(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::SINGLEUSER,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Save,
            params,
        )
        .build()
    }

    fn BuildUserToDatabase(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::SINGLEUSER,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Save,
            params,
        )
        .build()
    }

    fn BuildDBLoader(params: &str) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::LOADER,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Save,
            params,
        )
        .build()
    }

    pub fn CreateProtocol(function: &str, params: &str) -> Protocol {
        let functionEnumResult = function.parse::<GeneralFuncton>();
        if let Ok(functionEnum) = functionEnumResult {
            match functionEnum {
                GeneralFuncton::DBLoader => {
                    return BuildDBLoader(params);
                }
                GeneralFuncton::GetMainConfig => {
                    return BuildMainConfig(params);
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
    path: Option<&str>,
    protocol: &Protocol::Builder::Protocol,
    callbackHandler: BuildOperationHandling,
) -> anyhow::Result<Box<dyn IResponse>, std::io::Error> {
    let s = getInstance();
    let seqManager = s.inner.lock().unwrap();
    let mut domain = seqManager.setup(path, protocol, callbackHandler);
    if let Ok(response) = domain.apply() {
        return Ok(response);
    }

    Err(Error::from(ErrorKind::PermissionDenied).into())
}
