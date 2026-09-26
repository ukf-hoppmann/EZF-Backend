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
pub mod PatientManager;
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

#[cfg(test)]
mod unit_tests {
    use super::*;
    use Entities::Data::ConfigCore::MainConfig;
    use Entities::Interfaces::{ KindOfDataAccessType, KindOfRepoType, KindOfUserFunction };
    use UseCases::Operation::KindOfOperation;
    use UseCases::Protocol::Builder::{ Protocol, ProtocolBuilder };
    use UseCases::Requests::{
        LoadDatabaseRequest::LoadDatabaseRequest,
        SaveDatabaseRequest::SaveDatabaseRequest,
    };

    fn protocol(
        access_type: KindOfDataAccessType,
        operation: KindOfOperation,
        params: &str
    ) -> Protocol {
        ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::COREDATAREPO,
            access_type,
            operation,
            params
        ).build()
    }

    #[test]
    fn file_load_request_handler_uses_load_operation() {
        let protocol = protocol(
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            "does-not-have-to-exist*.json"
        );
        let request = build_file_request_handler(None, &protocol);

        assert_eq!(request.getOperation(), KindOfOperation::Load);
    }

    #[test]
    fn file_save_request_handler_uses_save_operation() {
        let protocol = protocol(
            KindOfDataAccessType::FILES,
            KindOfOperation::Save,
            "does-not-have-to-exist*.json;/target"
        );
        let request = build_file_request_handler(None, &protocol);

        assert_eq!(request.getOperation(), KindOfOperation::Save);
    }

    #[test]
    fn database_load_request_handler_splits_query_parameters() {
        let protocol = protocol(
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            "MolgenDB|QueryPatientIdentifierListResultData"
        );
        let request = build_database_request_handler(&protocol);
        let typed = request
            .downcast_ref::<LoadDatabaseRequest>()
            .expect("load database protocol should create a LoadDatabaseRequest");

        assert_eq!(request.getOperation(), KindOfOperation::Load);
        assert_eq!(
            typed.queries,
            vec!["MolgenDB".to_string(), "QueryPatientIdentifierListResultData".to_string()]
        );
        assert_eq!(typed.repository, KindOfRepoType::COREDATAREPO);
        assert_eq!(typed.userFunction, KindOfUserFunction::PATIENTLIST);
    }

    #[test]
    fn database_save_request_handler_keeps_save_parameter_as_single_query() {
        let protocol = protocol(
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Save,
            "MolgenDB;InsertProcessValues"
        );
        let request = build_database_request_handler(&protocol);
        let typed = request
            .downcast_ref::<SaveDatabaseRequest>()
            .expect("save database protocol should create a SaveDatabaseRequest");

        assert_eq!(request.getOperation(), KindOfOperation::Save);
        assert_eq!(typed.queries, vec!["MolgenDB;InsertProcessValues".to_string()]);
        assert_eq!(typed.repository, KindOfRepoType::COREDATAREPO);
        assert_eq!(typed.userFunction, KindOfUserFunction::PATIENTLIST);
    }

    #[test]
    fn operation_handler_wraps_file_load_datasource() {
        let protocol = protocol(
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            "does-not-have-to-exist*.json"
        );
        let operation = build_operation_handler(None, &protocol);

        assert!(operation.getDatasource().is_some());
    }

    #[test]
    fn operation_handler_wraps_database_save_datasource() {
        let protocol = protocol(
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Save,
            "MolgenDB;InsertProcessValues"
        );
        let operation = build_operation_handler(None, &protocol);

        assert!(operation.getDatasource().is_some());
    }

    #[test]
    #[should_panic(expected = "Unsupported data access type")]
    fn operation_handler_rejects_unknown_data_access_type() {
        let protocol = protocol(KindOfDataAccessType::Unknown, KindOfOperation::Load, "");
        let _ = build_operation_handler(None, &protocol);
    }

    #[test]
    #[should_panic(expected = "Unsupported file operation type")]
    fn file_request_handler_rejects_unknown_operation() {
        let protocol = protocol(KindOfDataAccessType::FILES, KindOfOperation::Unknown, "");
        let _ = build_file_request_handler(None, &protocol);
    }

    #[test]
    #[should_panic(expected = "Unsupported database operation type")]
    fn database_request_handler_rejects_unknown_operation() {
        let protocol = protocol(KindOfDataAccessType::DATABASE, KindOfOperation::Unknown, "");
        let _ = build_database_request_handler(&protocol);
    }

    #[test]
    fn main_config_factory_returns_configured_instance_or_existing_instance() {
        let expected = MainConfig {
            baseUrlExtension: Some("/unit-test".to_string()),
            systemuser: "unit_test_user".to_string(),
            oiclientid: "ezf-backend".to_string(),
            ..Default::default()
        };

        let before = MainSetup::MainConfigFactory::try_get_config();
        if before.is_none() {
            MainSetup::MainConfigFactory::create_instance(&expected);
        }

        let actual = MainSetup::MainConfigFactory::get_config();
        if let Some(existing) = before {
            assert_eq!(actual, existing);
        } else {
            assert_eq!(actual, expected);
        }
    }
}
