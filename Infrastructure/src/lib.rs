//! # Infrastructure Library
//!
//! This module provides the core infrastructure for handling data access operations in the application.
//! It defines functions to build operation handlers and request handlers for both file and database access types.
//!
//! ## Modules
//! - `Datasource`: Contains implementations for different data sources (e.g., File, Database).
//! - `MainSetup`: Handles main setup routines for the infrastructure.
//! - `Responses`: Contains response types and utilities.
//! - `Test`: Internal module for testing purposes.
//!
//! ## Functions
//!
//! ### `BuildOperationHandler`
//! Creates a new operation handler based on the provided protocol and root path. It determines the type of data access (file or database),
//! builds the appropriate request handler, and returns an operation handler for loading or saving data.
//!
//! ### `BuildFileRequestHandler`
//! Constructs a new file request handler based on the operation specified in the protocol (load or save).
//!
//! ### `BuildDatabaseRequestHandler`
//! Constructs a new database request handler based on the operation specified in the protocol (load or save).
//!
//! ## Usage
//! These functions are intended to be used as entry points for setting up data access operations in the application,
//! abstracting away the details of request and operation construction.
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
