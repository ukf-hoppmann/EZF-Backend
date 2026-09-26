#![allow(non_snake_case)]
/// # MolgenDB Plugin
///
/// A database plugin implementation for MolgenDB that provides data access and manipulation
/// operations through a pluggable architecture. This module handles loading/unloading,
/// configuration management, and request processing with optional caching support.
///
/// ## Features
///
/// - **Cache Support**: Conditional compilation with `support_cache` feature enables
///   caching of patient count results and complex patient row data
/// - **No Cache Support**: Alternative `no_cache_support` feature for cache-free operations
/// - **Async Runtime**: Uses Tokio runtime for asynchronous database operations
/// - **Dynamic Configuration**: Loads MsSQL configuration from external config files
///
/// ## Modules
///
/// - `EnumHelpers`: Helper functions for enum operations
/// - `DataAccess`: Data access layer implementation
/// - `Filtering`: Filtering and caching mechanisms (requires `support_cache` feature)
/// - `InternalData`: Internal data structures and schemes
/// - `LoadResponse`: Handles load operation responses
/// - `SaveResponse`: Handles save operation responses
/// - `Transformation`: Data transformation utilities
///
/// ## String Representation
///
/// The plugin is identified by `KindOfDatabase::MolgenDB` string representation.
///
/// ## Compile-Time Validation
///
/// The module enforces mutually exclusive cache modes and requires exactly one to be enabled.
/// If neither or both `support_cache` and `no_cache_support` features are enabled, compilation will fail.

mod tests;
mod EnumHelpers;
mod LoadResponse;
mod SaveResponse;
mod GenericDatabase;
pub(crate) mod DataAccess;
pub(crate) mod Filtering;
pub(crate) mod InternalData;
pub(crate) mod Transformation;

#[cfg(feature = "support_cache")]
use crate::Filtering::CachedFilterManager::{
    cache_factory::SingletonReader,
    raw_cache_factory::SingletonRawReader,
};
use function_name::named;
use DatabaseContracts::{ DatabaseError, DatabaseRequest, DatabaseResponse };
#[cfg(feature = "support_cache")]
use std::sync::OnceLock;
use std::{ any::Any, path::PathBuf };

use welds::connections::mssql::MssqlClient;

use Common::{
    Database::{
        MsSql::Config::MsSqlConfig::Config,
        MsSqlWorker::{ establishConnector, removeConnector },
    },
    Interfaces::IDynamic::IDynamic,
};
use Entities::{
    Data::Error::ErrorData,
    Interfaces::KindOfUserFunction,
    Repositories::ErrorRepository::ErrorRepository,
};
use Infrastructure::{
    BuildDatabaseRequestHandler,
    Datasource::KindOfDatabase,
    Responses::ErrorResponse::ErrorResponse,
};
use UseCases::{
    declare_plugin,
    Interfaces::{
        IDataSource::IDataSource,
        IDomain::IDomain,
        IOperation::IOperation,
        IPlugin::IPlugin,
        IRequest::IRequest,
        IResponse::IResponse,
    },
    Operation::KindOfOperation,
    Protocol::Builder::Protocol,
};

#[cfg(all(feature = "support_cache", feature = "no_cache_support"))]
compile_error!("Features `support_cache` and `no_cache_support` are mutually exclusive.");

#[cfg(not(any(feature = "support_cache", feature = "no_cache_support")))]
compile_error!("Enable exactly one cache mode: `support_cache` or `no_cache_support`.");

#[cfg(feature = "support_cache")]
static CACHE_INSTANCE_1: OnceLock<SingletonReader<InternalData::Scheme::AggregatedPatientCountResultData>> =
    OnceLock::new();

#[cfg(feature = "support_cache")]
static CACHE_INSTANCE_2: OnceLock<SingletonRawReader<InternalData::Scheme::ProcessViewModels::ComplexPatientRow>> =
    OnceLock::new();

static TOKIO_RUNTIME: std::sync::OnceLock<anyhow::Result<tokio::runtime::Runtime>> = std::sync::OnceLock::new();

fn runtime() -> anyhow::Result<&'static tokio::runtime::Runtime> {
    TOKIO_RUNTIME.get_or_init(|| tokio::runtime::Runtime::new().map_err(anyhow::Error::from))
        .as_ref()
        .map_err(|err| anyhow::anyhow!("Failed to create Tokio runtime for MolgenDb plugin: {err}"))
}

pub(crate) fn logErrorMessage(
    functionName: &str,
    userFunction: &KindOfUserFunction,
    errorRepo: &Box<ErrorRepository>
) {
    let message = errorRepo.error
        .as_ref()
        .and_then(|e| e.downcast_ref::<ErrorData>())
        .map(|error_data| {
            error_data.detailedMessage.as_deref().unwrap_or(error_data.userMessage.as_str())
        })
        .unwrap_or("Unknown error");

    log::error!(
        "Internal {} -> function ID: {}, error: {}",
        functionName,
        userFunction,
        message
    );
}

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub struct MolgenDb {
    loaded: bool,
    config: Config,
    request: Option<Box<dyn IRequest>>,
}

impl IDynamic for MolgenDb {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Clone for MolgenDb {
    fn clone(&self) -> Self {
        Self {
            loaded: self.loaded,
            config: self.config.clone(),
            request: self.request.as_ref().map(|r| r.to_box()),
        }
    }
}

impl IOperation for MolgenDb {
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        self.to_src_box().apply(user)
    }

    fn getDatasource(&self) -> Option<Box<dyn IDataSource>> {
        Some(self.to_src_box())
    }

    fn to_op_box(&self) -> Box<dyn IOperation> {
        Box::new(self.clone())
    }
}

impl IDomain for MolgenDb {
    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        Some(self.to_op_box())
    }

    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        self.to_op_box().apply(user)
    }
}

fn cache_actor_for_request(request: &DatabaseRequest) -> Option<String> {
    match request {
        DatabaseRequest::Execute(request) => request.context.actor.clone(),
        DatabaseRequest::Query(_) => None,
    }
}

#[cfg(feature = "support_cache")]
fn invalidate_dataset_caches(actor: &str) {
    Filtering::CachedFilterManager::cache_factory::notify_dataset_changed(
        &CACHE_INSTANCE_1,
        actor,
        true
    );
    Filtering::CachedFilterManager::raw_cache_factory::notify_dataset_changed(
        &CACHE_INSTANCE_2,
        actor,
        true
    );
}

impl IPlugin for MolgenDb {
    fn execute_database(
        &mut self,
        request: DatabaseRequest
    ) -> Result<DatabaseResponse, DatabaseError> {
        #[cfg(feature = "support_cache")]
        let cache_actor = cache_actor_for_request(&request);

        let runtime = runtime().map_err(|error| {
            DatabaseError::new(DatabaseContracts::DatabaseErrorKind::Connection, error.to_string())
        })?;

        let response = GenericDatabase::execute(&self.config, request, runtime)?;

        #[cfg(feature = "support_cache")]
        if let Some(actor) = cache_actor.as_deref() {
            invalidate_dataset_caches(actor);
        }

        Ok(response)
    }

    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        KindOfDatabase::MolgenDB.to_string()
    }

    fn on_load(&mut self) -> bool {
        if self.loaded {
            return true;
        }

        let path = UseCases::GetPluginDatabaseConfigPath(&self.name());
        let absolute_path = path.join(Infrastructure::Datasource::PLUGIN_CONFIGFILE.to_string());

        let Some(configfile) = absolute_path.to_str() else {
            log::error!("Internal MolgenDb::on_load -> config path is not valid UTF-8");
            return false;
        };

        let read_result = Common::Helper::Functions::readfiletostring(configfile);
        let Ok(json) = read_result.as_ref() else {
            log::error!(
                "Internal MolgenDb::on_load -> failed to read config file: {}",
                configfile
            );
            return false;
        };

        let binding = PathBuf::from(configfile);
        let Some(parent) = binding.parent() else {
            log::error!("Internal MolgenDb::on_load -> config path has no parent directory");
            return false;
        };

        let path = parent.to_string_lossy().to_string();

        match Config::builder().read_config(json) {
            Ok(builder) => {
                self.config = builder.build(Some(&path));
                self.loaded = true;
                true
            }
            Err(err) => {
                log::error!(
                    "Internal MolgenDb::on_load -> failed to parse config: {}",
                    err
                );
                false
            }
        }
    }

    fn on_unload(&mut self) -> bool {
        if !self.loaded {
            return true;
        }

        if removeConnector().is_err() {
            return false;
        }

        self.loaded = false;
        true
    }

    fn getDomain(&mut self) -> &mut dyn IDomain {
        self
    }

    fn domainSetup(&mut self, _path: Option<&str>, protocol: &Protocol) {
        self.request = Some(BuildDatabaseRequestHandler(protocol));
    }

    fn isLoaded(&self) -> bool {
        self.loaded
    }
}

impl IDataSource for MolgenDb {
    #[named]
    fn apply(&mut self, _user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        log::debug!("{} invoked ...", "MolgenDB::".to_string() + function_name!());

        let Some(request) = self.request.as_deref() else {
            let x: &'static str = Box::leak(
                "MolgenDb request missing; domainSetup() was not called"
                    .to_string()
                    .into_boxed_str()
            );

            let error = welds::connections::Error::Bb8(x);
            return Ok(Box::new(ErrorResponse::build::<welds::connections::Error>(&error, None)));
        };

        let operation = request.getOperation();

        #[cfg(feature = "support_cache")]
        Filtering::CachedFilterManager::cache_factory::register_dataset_changed(
            &CACHE_INSTANCE_1,
            _user
        );

        #[cfg(feature = "support_cache")]
        Filtering::CachedFilterManager::raw_cache_factory::register_dataset_changed(
            &CACHE_INSTANCE_2,
            _user
        );

        let runtime = match runtime() {
            Ok(runtime) => runtime,
            Err(err) => {
                let x: &'static str = Box::leak(err.to_string().into_boxed_str());
                let error = welds::connections::Error::Bb8(x);
                return Ok(
                    Box::new(ErrorResponse::build::<welds::connections::Error>(&error, None))
                );
            }
        };
        let _guard = runtime.enter();

        let mut connector_result = establishConnector(&self.config);

        let response: Box<dyn IResponse> = match connector_result.as_mut() {
            Ok(connector) =>
                self.build_response(
                    #[cfg(feature = "support_cache")] &CACHE_INSTANCE_1,
                    #[cfg(feature = "support_cache")] &CACHE_INSTANCE_2,
                    connector,
                    request.to_box(),
                    operation
                ),
            Err(err) => { Box::new(ErrorResponse::build::<welds::connections::Error>(&err, None)) }
        };

        Ok(response)
    }

    fn getRequest(&self) -> &dyn IRequest {
        self.request.as_deref().expect("MolgenDb request missing; did you call domainSetup()?")
    }

    fn to_src_box(&self) -> Box<dyn IDataSource> {
        Box::new(self.clone())
    }
}

impl MolgenDb {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn build_response(
        &self,
        #[cfg(
            feature = "support_cache"
        )] instance1: &'static OnceLock<SingletonReader<InternalData::Scheme::AggregatedPatientCountResultData>>,
        #[cfg(
            feature = "support_cache"
        )] instance2: &'static OnceLock<SingletonRawReader<InternalData::Scheme::ProcessViewModels::ComplexPatientRow>>,
        connector: &mut MssqlClient,
        request: Box<dyn IRequest>,
        operation: KindOfOperation
    ) -> Box<dyn IResponse> {
        match operation {
            KindOfOperation::Load => {
                #[cfg(feature = "support_cache")]
                let response = LoadResponse::LoadResponse::build(
                    instance1,
                    instance2,
                    connector,
                    &self.config,
                    request
                );

                #[cfg(feature = "no_cache_support")]
                let response = LoadResponse::LoadResponse::build(connector, &self.config, request);

                Box::new(response)
            }
            KindOfOperation::Save => {
                #[cfg(feature = "support_cache")]
                let response = SaveResponse::SaveResponse::build(
                    instance1,
                    instance2,
                    connector,
                    &self.config,
                    request
                );

                #[cfg(feature = "no_cache_support")]
                let response = SaveResponse::SaveResponse::build(connector, &self.config, request);

                Box::new(response)
            }
            _ => {
                let error = welds::connections::Error::ColumnNotFound(
                    "Configuration setup failed".to_string()
                );
                Box::new(ErrorResponse::build::<welds::connections::Error>(&error, None))
            }
        }
    }
}

#[cfg(test)]
mod database_execution_context_tests {
    use super::*;

    #[test]
    fn cache_actor_is_only_taken_from_execute_context() {
        let execute = DatabaseRequest::Execute(DatabaseContracts::ExecuteRequest {
            statement: "UPDATE patients SET last_name = @p1".to_owned(),
            parameters: Vec::new(),
            context: DatabaseContracts::DatabaseExecutionContext::for_actor("user-1"),
        });
        let query = DatabaseRequest::Query(DatabaseContracts::QueryRequest {
            statement: "SELECT id FROM patients".to_owned(),
            parameters: Vec::new(),
            columns: Vec::new(),
        });

        assert_eq!(cache_actor_for_request(&execute).as_deref(), Some("user-1"));
        assert_eq!(cache_actor_for_request(&query), None);
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(MolgenDb::new())
}

declare_plugin!(CreatePlugin);
