use crate::Interfaces::IRequest::IRequest;
use function_name::named;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;
use Entities::{
    Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
    Protocol::Parser::parseProtocol,
};

#[derive(Default)]
pub struct LoadDatabaseRequest {
    pub queries: Vec<String>,
    pub repository: KindOfRepoType,
    pub userFunction: KindOfUserFunction,
}

impl IDynamic for LoadDatabaseRequest {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IRequest for LoadDatabaseRequest {
    fn getOperation(&self) -> crate::Operation::KindOfOperation {
        crate::Operation::KindOfOperation::Load
    }
}

impl LoadDatabaseRequest {
    #[named]
    pub fn Build(protocol: &str) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadDatabaseRequest::".to_string() + function_name!())],
        );

        let mut request = LoadDatabaseRequest::default();

        let protocolRef = parseProtocol(protocol);
        if let Some(protocol) = protocolRef.as_ref() {
            request.userFunction = protocol.userfunction;
            request.repository = protocol.repoType;
            if protocol.accesstype == KindOfDataAccessType::QUERIES {
                request.CreateQueryList(&protocol.params);
            }
        }

        request
    }

    fn CreateQueryList(&mut self, params: &str) {
        let c = params.chars().nth(0);
        match c {
            _ => {
                self.queries.push(params.to_string());
            }
        }
    }
}
