/// Imports the `IRequest` trait from the `Interfaces::IRequest` module and the `Protocol` struct from the `Protocol::Builder` module.
/// These imports are used to define and handle requests related to loading a database.
use crate::{Interfaces::IRequest::IRequest, Protocol::Builder::Protocol};
use function_name::named;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction};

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
    pub fn Build(protocol: &Protocol) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadDatabaseRequest::".to_string() + function_name!())],
        );

        let mut this = LoadDatabaseRequest::default();
        this.userFunction = protocol.userfunction;
        this.repository = protocol.repoType;
        if protocol.accesstype == KindOfDataAccessType::DATABASE {
            this.CreateQueryList(&protocol.params);
        }

        this
    }

    fn CreateQueryList(&mut self, params: &str) {
        let querylist: Vec<_> = params.split('|').collect();
        for query in querylist {
            self.queries.push(query.to_string());
        }
    }
}
