#![allow(non_snake_case)]

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

use Entities::Interfaces::KindOfDataAccessType;
use UseCases::{
    Interfaces::{IDataSource::IDataSource, IOperation::IOperation, IRequest::IRequest},
    Operation::KindOfOperation,
    Protocol::Builder::Protocol,
    Requests::{
        LoadDatabaseRequest::LoadDatabaseRequest, LoadFileRequest::LoadFileRequest,
        SaveDatabaseRequest::SaveDatabaseRequest, SaveFileRequest::SaveFileRequest,
    },
};

pub mod Datasource;
pub mod Interfaces;
pub mod MainSetup;
pub mod Responses;
pub(crate) mod Test;

/*
 * This function is used to create a new operation
 */
pub fn BuildOperationHandler(rootpath: Option<&str>, protocol: &Protocol) -> Box<dyn IOperation> {
    let op;
    let datasource: Box<dyn IDataSource>;

    match protocol.accesstype {
        KindOfDataAccessType::FILES => {
            let request = BuildFileRequestHandler(rootpath, protocol);
            op = request.getOperation();
            datasource = Box::new(Datasource::File::File::new(request));
        }
        KindOfDataAccessType::DATABASE => {
            let request = BuildDatabaseRequestHandler(protocol);
            op = request.getOperation();
            datasource = Box::new(Datasource::Database::Database::new(request));
        }
        _ => unimplemented!(),
    }

    match op {
        KindOfOperation::Load => Box::new(UseCases::Operation::Load::Load::new(datasource)),
        KindOfOperation::Save => Box::new(UseCases::Operation::Save::Save::new(datasource)),
        _ => unimplemented!(),
    }
}

/*
 * This function is used to create a new file request
 */
pub fn BuildFileRequestHandler(rootpath: Option<&str>, protocol: &Protocol) -> Box<dyn IRequest> {
    match protocol.operation {
        KindOfOperation::Load => Box::new(LoadFileRequest::Build(rootpath, &protocol)),
        KindOfOperation::Save => Box::new(SaveFileRequest::Build(rootpath, &protocol)),
        _ => unimplemented!(),
    }
}

/*
 * This function is used to create a new database request
 */
pub fn BuildDatabaseRequestHandler(protocol: &Protocol) -> Box<dyn IRequest> {
    match protocol.operation {
        KindOfOperation::Load => Box::new(LoadDatabaseRequest::Build(&protocol)),
        KindOfOperation::Save => Box::new(SaveDatabaseRequest::Build(&protocol)),
        _ => unimplemented!(),
    }
}
