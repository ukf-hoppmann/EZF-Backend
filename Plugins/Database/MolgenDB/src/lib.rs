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
/// - `Filtering`: Filtering and cache invalidation helpers (requires `support_cache` feature)
/// - `InternalData`: Internal data structures used by cache state
/// - `GenericDatabase`: Domain-neutral database execution
///
/// ## String Representation
///
/// The plugin is identified by `KindOfDatabase::MolgenDB` string representation.
///
/// ## Compile-Time Validation
///
/// The module enforces mutually exclusive cache modes and requires exactly one to be enabled.
/// If neither or both `support_cache` and `no_cache_support` features are enabled, compilation will fail.

mod EnumHelpers;
mod GenericDatabase;
pub(crate) mod Filtering;
pub(crate) mod InternalData;

#[cfg(feature = "support_cache")]
use crate::Filtering::CachedFilterManager::{
    cache_factory::SingletonReader,
    raw_cache_factory::SingletonRawReader,
};
use DatabaseContracts::{ DatabaseError, DatabaseRequest, DatabaseResponse };
#[cfg(feature = "support_cache")]
use std::sync::OnceLock;
use std::path::PathBuf;

use Common::Database::{ MsSql::Config::MsSqlConfig::Config, MsSqlWorker::removeConnector };
use Infrastructure::Datasource::KindOfDatabase;
use UseCases::{
    declare_plugin,
    Plugin::{ApiContract::{PluginKind, PluginManifest}, IPlugin::IPlugin},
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

#[repr(C)]
#[repr(align(1))]
#[derive(Default, Clone)]
pub struct MolgenDb {
    loaded: bool,
    config: Config,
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

    fn manifest(&self) -> PluginManifest {
        PluginManifest::new(self.name(), env!("CARGO_PKG_VERSION"), PluginKind::DataSource)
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
            log::error!("Internal MolgenDb::on_load -> failed to read config file: {}", configfile);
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
                log::error!("Internal MolgenDb::on_load -> failed to parse config: {}", err);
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

    fn isLoaded(&self) -> bool {
        self.loaded
    }
}

impl MolgenDb {
    pub(crate) fn new() -> Self {
        Self::default()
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
