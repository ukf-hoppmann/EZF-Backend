#![allow(non_snake_case)]

pub mod Interfaces;
pub mod Operation;
pub mod Plugin;
pub mod Requests;
pub mod SeqManager;

use std::{
    io::{Error, ErrorKind},
    sync::{Mutex, OnceLock},
};
use Interfaces::{
    IDataSource::IDataSource, IDomain::IDomain, IOperation::IOperation, IResponse::IResponse,
};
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
    inner: Mutex<Loader>,
}

/*
 * This struct represents the loader
 */
struct Loader {
    /*
     * This field represents the sequence manager
     */
    seqManager: SeqManager::SeqManager,
}

impl Loader {
    pub fn new() -> Self {
        Self {
            seqManager: SeqManager::SeqManager::default(),
        }
    }
}

/*
 * This function returns the instance
 */
fn getInstance() -> &'static SingletonReader {
    static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
    INSTANCE.get_or_init(|| SingletonReader {
        inner: Mutex::new(Loader::new()),
    })
}

/*
 * This function is used to run the sequence manager action
 */
pub fn ApplySeqManager(operation: Box<dyn IOperation>) -> anyhow::Result<Box<dyn IResponse>> {
    let s = getInstance();
    let loader = s.inner.lock().unwrap();
    let mut domain = loader.seqManager.setup(operation);
    if let Ok(response) = domain.apply() {
        return Ok(response);
    }

    Err(Error::from(ErrorKind::PermissionDenied).into())
}

/*
 * This function is used to create a new operation
 */
pub fn BuildOperation(dataSource: Box<dyn IDataSource>) -> Box<dyn IOperation> {
    let request = dataSource.getRequest();
    match request.getOperation() {
        Operation::KindOfOperation::Load => Box::new(crate::Operation::Load::Load::new(dataSource)),
        Operation::KindOfOperation::Save => Box::new(crate::Operation::Save::Save::new(dataSource)),
        _ => unimplemented!(),
    }
}
