/// Imports the `IRequest` trait from the `Interfaces::IRequest` module and the `Protocol` struct from the `Protocol::Builder` module.
/// These imports are used to define and handle request logic and protocol building within the `SaveDatabaseRequest` context.
use crate::{Interfaces::IRequest::IRequest, Protocol::Builder::Protocol};
use function_name::named;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction};

#[repr(C)]
#[derive(Default, Debug, Clone, Hash)]
pub struct SaveDatabaseRequest {
    pub queries: Vec<String>,
    pub repository: KindOfRepoType,
    pub userFunction: KindOfUserFunction,
}

unsafe impl Send for SaveDatabaseRequest {}
unsafe impl Sync for SaveDatabaseRequest {}

impl IDynamic for SaveDatabaseRequest {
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

impl IRequest for SaveDatabaseRequest {
    fn getOperation(&self) -> crate::Operation::KindOfOperation {
        crate::Operation::KindOfOperation::Save
    }

    fn to_box(&self) -> Box<dyn IRequest> {
        let mut this = SaveDatabaseRequest::default();
        this.queries = self.queries.clone();
        this.repository = self.repository;
        this.userFunction = self.userFunction;
        Box::new(this)
    }
}

impl SaveDatabaseRequest {
    #[named]
    pub fn Build(protocol: &Protocol) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SaveDatabaseRequest::".to_string() + function_name!())],
        );

        let mut this = SaveDatabaseRequest::default();
        this.userFunction = protocol.userfunction;
        this.repository = protocol.repoType;
        if protocol.accesstype == KindOfDataAccessType::DATABASE {
            this.CreateQueryList(&protocol.params);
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
