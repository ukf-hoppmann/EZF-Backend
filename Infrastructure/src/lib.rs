#![allow(non_snake_case)]

/// Builds an operation handler based on the provided protocol configuration.
///
/// This function acts as a factory, creating the appropriate request handler
/// and data source based on the [`KindOfDataAccessType`] specified in the protocol,
/// then wrapping them in the corresponding operation (Load or Save).
///
/// # Arguments
///
/// * `rootpath` - An optional root path used for file-based data access.
/// * `protocol` - A reference to the [`Protocol`] containing the access type and operation kind.
///
/// # Returns
///
/// A boxed [`IOperation`] trait object representing the constructed operation handler.
///
/// # Panics
///
/// Panics if an unsupported [`KindOfDataAccessType`] or [`KindOfOperation`] is encountered.

/// Builds a file-based request handler based on the provided protocol configuration.
///
/// # Arguments
///
/// * `rootpath` - An optional root path used as the base directory for file operations.
/// * `protocol` - A reference to the [`Protocol`] containing the operation kind.
///
/// # Returns
///
/// A boxed [`IRequest`] trait object representing the file request handler.
///
/// # Panics
///
/// Panics if an unsupported [`KindOfOperation`] is encountered.

/// Builds a database-based request handler based on the provided protocol configuration.
///
/// # Arguments
///
/// * `protocol` - A reference to the [`Protocol`] containing the operation kind.
///
/// # Returns
///
/// A boxed [`IRequest`] trait object representing the database request handler.
///
/// # Panics
///
/// Panics if an unsupported [`KindOfOperation`] is encountered.

/// PascalCase alias for [`build_operation_handler`].
///
/// Provided for compatibility with PascalCase naming conventions.

/// PascalCase alias for [`build_file_request_handler`].
///
/// Provided for compatibility with PascalCase naming conventions.

/// PascalCase alias for [`build_database_request_handler`].
///
/// Provided for compatibility with PascalCase naming conventions.
use Entities::Interfaces::KindOfDataAccessType;
use UseCases::{
    Interfaces::{ IDataSource::IDataSource, IOperation::IOperation, IRequest::IRequest },
    Operation::KindOfOperation,
    Protocol::Builder::Protocol,
    Requests::{
        LoadDatabaseRequest::LoadDatabaseRequest,
        LoadFileRequest::LoadFileRequest,
        SaveDatabaseRequest::SaveDatabaseRequest,
        SaveFileRequest::SaveFileRequest,
    },
};

pub mod Datasource;
pub mod MainSetup;
pub mod Responses;
pub(crate) mod Test;

pub fn build_operation_handler(rootpath: Option<&str>, protocol: &Protocol) -> Box<dyn IOperation> {
    let request = match protocol.accesstype {
        KindOfDataAccessType::FILES => build_file_request_handler(rootpath, protocol),
        KindOfDataAccessType::DATABASE => build_database_request_handler(protocol),
        unsupported => panic!("Unsupported data access type: {:?}", unsupported),
    };

    let operation = request.getOperation();
    let datasource: Box<dyn IDataSource> = match protocol.accesstype {
        KindOfDataAccessType::FILES => Box::new(Datasource::File::File::new(request)),
        KindOfDataAccessType::DATABASE => Box::new(Datasource::Database::Database::new(request)),
        unsupported => panic!("Unsupported data access type: {:?}", unsupported),
    };

    match operation {
        KindOfOperation::Load => Box::new(UseCases::Operation::Load::Load::new(datasource)),
        KindOfOperation::Save => Box::new(UseCases::Operation::Save::Save::new(datasource)),
        unsupported => panic!("Unsupported operation type: {:?}", unsupported),
    }
}

pub fn build_file_request_handler(
    rootpath: Option<&str>,
    protocol: &Protocol
) -> Box<dyn IRequest> {
    match protocol.operation {
        KindOfOperation::Load => Box::new(LoadFileRequest::Build(rootpath, protocol)),
        KindOfOperation::Save => Box::new(SaveFileRequest::Build(rootpath, protocol)),
        unsupported => panic!("Unsupported file operation type: {:?}", unsupported),
    }
}

pub fn build_database_request_handler(protocol: &Protocol) -> Box<dyn IRequest> {
    match protocol.operation {
        KindOfOperation::Load => Box::new(LoadDatabaseRequest::Build(protocol)),
        KindOfOperation::Save => Box::new(SaveDatabaseRequest::Build(protocol)),
        unsupported => panic!("Unsupported database operation type: {:?}", unsupported),
    }
}

pub fn BuildOperationHandler(rootpath: Option<&str>, protocol: &Protocol) -> Box<dyn IOperation> {
    build_operation_handler(rootpath, protocol)
}

pub fn BuildFileRequestHandler(rootpath: Option<&str>, protocol: &Protocol) -> Box<dyn IRequest> {
    build_file_request_handler(rootpath, protocol)
}

pub fn BuildDatabaseRequestHandler(protocol: &Protocol) -> Box<dyn IRequest> {
    build_database_request_handler(protocol)
}
