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
) -> anyhow::Result<Box<dyn IResponse>> {
    let s = getInstance();
    let seqManager = s.inner.lock().unwrap();
    let mut domain = seqManager.setup(path, protocol, callbackHandler);
    if let Ok(response) = domain.apply() {
        return Ok(response);
    }

    Err(Error::from(ErrorKind::PermissionDenied).into())
}
