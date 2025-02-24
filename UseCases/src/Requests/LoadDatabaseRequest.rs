use crate::Interfaces::IRequest::IRequest;
use function_name::named;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;
use Entities::{
    Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
    Protocol::Parser::parseProtocol,
};

#[repr(C)]
#[derive(Default, Debug, Clone, Eq, PartialEq)]
pub struct LoadDatabaseRequest {
    pub queries: Vec<String>,
    pub repository: KindOfRepoType,
    pub userFunction: KindOfUserFunction,
}

unsafe impl Send for LoadDatabaseRequest {}
unsafe impl Sync for LoadDatabaseRequest {}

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

    fn to_box(&self) -> Box<dyn IRequest> {
        let mut this = LoadDatabaseRequest::default();
        this.queries = self.queries.clone();
        this.repository = self.repository;
        this.userFunction = self.userFunction;
        Box::new(this)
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

        let mut this = LoadDatabaseRequest::default();
        let protocolRef = parseProtocol(protocol);
        if let Some(protocol) = protocolRef.as_ref() {
            this.userFunction = protocol.userfunction;
            this.repository = protocol.repoType;
            if protocol.accesstype == KindOfDataAccessType::QUERIES {
                this.CreateQueryList(&protocol.params);
            }
        }

        this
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
