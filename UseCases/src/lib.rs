#![allow(non_snake_case)]

use std::sync::{Mutex, OnceLock};

use Interfaces::{IDataSource::IDataSource, IDomain::IDomain, IOperation::IOperation};

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

pub mod Interfaces;
pub mod Operation;
pub mod Plugin;
pub mod Requests;
pub mod SeqManager;
pub(crate) mod Test;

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
 * This function is used to create a new sequence manager
 */
pub fn SetupSeqManager(operation: Box<dyn IOperation>) -> Box<dyn IDomain> {
    let s = getInstance();
    let loader = s.inner.lock().unwrap();
    Box::new(loader.seqManager.setup(operation))
}

/*
 * This function is used to create a new operation
 */
pub fn CreateOperation(dataSource: Box<dyn IDataSource>) -> Box<dyn IOperation> {
    let request = dataSource.getRquest();
    match request.getOperation() {
        Operation::KindOfOperation::Load => Box::new(crate::Operation::Load::Load::new(dataSource)),
        Operation::KindOfOperation::Save => Box::new(crate::Operation::Save::Save::new(dataSource)),
        _ => unimplemented!(),
    }
}
