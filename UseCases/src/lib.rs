#![allow(non_snake_case)]

pub mod Interfaces;
pub mod Operation;
pub mod Plugin;
pub mod Protocol;
pub mod Requests;
pub mod SeqManager;

use std::{
    io::{Error, ErrorKind},
    sync::{Mutex, OnceLock},
};
use Interfaces::{IDomain::IDomain, IResponse::IResponse};
use Plugin::Factory::BuildOperationHandling;
#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

/*
 * This struct represents the singleton reader
 */
struct SingletonReader {
    /*
     * This field represents the inner
     */
    inner: Mutex<SeqManager::SeqManager>,
}

/*
 * This function returns the instance
 */
fn getInstance() -> &'static SingletonReader {
    static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
    INSTANCE.get_or_init(|| SingletonReader {
        inner: Mutex::new(SeqManager::SeqManager::default()),
    })
}

/*
 * This function is used to run the sequence manager action
 */
pub fn ApplySeqManager(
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
