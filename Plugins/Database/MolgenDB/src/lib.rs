//! # MolgenDB Plugin Library
//!
//! This crate implements the MolgenDB plugin for database operations, supporting integration with the EZF-Backend plugin system.
//!
//! ## Features
//! - Conditional support for caching via the `support_cache` feature.
//! - Implements interfaces for plugin lifecycle, domain, operation, and data source handling.
//! - Provides error logging and response handling for database operations.
//!
//! ## Main Components
//! - `MolgenDb`: The main struct representing the plugin, implementing traits for plugin, domain, operation, and data source interfaces.
//! - Error logging utilities for consistent error reporting.
//! - Plugin lifecycle management (`on_load`, `on_unload`, etc.).
//! - Request and response handling for database operations (load/save).
//!
//! ## Usage
//! The plugin is declared and instantiated via the `CreatePlugin` function and the `declare_plugin!` macro.
//!
//! ## Safety
//! The `MolgenDb` struct is marked as `Send` and `Sync` via unsafe implementations to allow safe sharing across threads.
//!
//! ## Modules
//! - `DataAccess`: Data access layer for the plugin.
//! - `Filtering`: Filtering utilities, with optional caching support.
//! - `InternalData`, `LoadResponse`, `SaveResponse`, `Test`, `Transformation`: Internal modules for various plugin functionalities.
//!
//! ## Dependencies
//! - Relies on external crates such as `welds`, `anyhow`, `async-std`, and others for database connectivity, error handling, and async operations.
//!
//! ## Example
//! ```rust
//! let plugin = MolgenDB::CreatePlugin();
//! plugin.on_load();
//! // Use plugin as needed...
//! plugin.on_unload();
//! ```
#![allow(non_snake_case)]

#[cfg(feature = "support_cache")]
use crate::{
    Filtering::CachedViewFilterManager::ViewCacheFactory::{
        register_dataset_changed, SingletonReader,
    },
    InternalData::Scheme::ProcessViewModels::AggregatedPatientsResultData,
};
use function_name::named;
#[cfg(feature = "support_cache")]
use std::sync::OnceLock;
use std::{any::Any, path::PathBuf, sync::Arc};
use welds::connections::{mssql::MssqlClient, Error};
use Common::{
    Database::{
        MsSql::Config::MsSqlConfig::Config,
        MsSqlWorker::{establishConnector, removeConnector},
    },
    Helper::Functions::to_static_str,
    Interfaces::IDynamic::IDynamic,
};
use Entities::{
    Data::Error::ErrorData, Interfaces::KindOfUserFunction,
    Repositories::ErrorRepository::ErrorRepository,
};
use Infrastructure::{
    BuildDatabaseRequestHandler, Datasource::KindOfDatabase, MainSetup::prepareStartup,
    Responses::ErrorResponse::ErrorResponse,
};
use UseCases::{
    declare_plugin,
    Interfaces::{
        IDataSource::IDataSource, IDomain::IDomain, IOperation::IOperation, IPlugin::IPlugin,
        IRequest::IRequest, IResponse::IResponse,
    },
    Operation::KindOfOperation,
    Protocol::Builder::Protocol,
};

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

mod DataAccess;
pub(crate) mod Filtering;
mod InternalData;
mod LoadResponse;
mod SaveResponse;
//pub mod Test;
pub(crate) mod Transformation;

pub(crate) fn logErrorMessage(
    functionName: &str,
    userFunction: &KindOfUserFunction,
    errorRepo: &Box<ErrorRepository>,
) {
    let errorData = errorRepo
        .error
        .as_ref()
        .unwrap()
        .downcast_ref::<ErrorData>()
        .unwrap();

    Common::Logging::Logger::Log::Dump(
        "Internal {} -> function ID: {}, error: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Error,
        &[
            &functionName,
            &userFunction.to_string(),
            errorData
                .detailedMessage
                .as_ref()
                .map(|s| s.as_str())
                .unwrap_or(errorData.userMessage.as_str()),
        ],
    );
}

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub struct MolgenDb {
    loaded: bool,
    config: Config,
    pub(crate) request: Option<Box<dyn IRequest>>,
    pub(crate) connector: Option<Arc<anyhow::Result<MssqlClient, Error>>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for MolgenDb {}
unsafe impl Sync for MolgenDb {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for MolgenDb {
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

impl Clone for MolgenDb {
    fn clone(&self) -> Self {
        let mut clonedRequest = None;
        if self.request.is_some() {
            clonedRequest = Some(self.request.as_ref().unwrap().to_box());
        }
        Self {
            loaded: self.loaded.clone(),
            config: self.config.clone(),
            request: clonedRequest,
            connector: self.connector.clone(),
        }
    }
}

impl IOperation for MolgenDb {
    /*
     * This function is used to apply the domain
     */
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        self.to_src_box().apply(user)
    }

    /*
        This function get the data source interface
    */
    fn getDatasource(&self) -> Option<Box<dyn IDataSource>> {
        Some(self.to_src_box())
    }

    /*
        This function get the operation interface
    */
    fn to_op_box(&self) -> Box<dyn IOperation> {
        let this = self.clone();
        Box::new(this)
    }
}

impl IDomain for MolgenDb {
    /*
        This function get the operation interface
    */
    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        Some(self.to_op_box())
    }

    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        self.to_op_box().apply(user)
    }
}

/*
 * This implementation is used to implement the IPlugin trait
*/
impl IPlugin for MolgenDb {
    /*
     * This function returns the name of the plugin
     */
    fn name(&self) -> &'static str {
        to_static_str(KindOfDatabase::MolgenDB.to_string())
    }

    /*
     * This function is called when the plugin is loaded
     */
    fn on_load(&mut self) -> bool {
        if !self.loaded {
            let path = UseCases::GetPluginDatabaseConfigPath(self.name());
            let absolute_path =
                path.join(Infrastructure::Datasource::PLUGIN_CONFIGFILE.to_string());
            let configfile = absolute_path.to_str().unwrap().to_string();

            let readResult = Common::Helper::Functions::readfiletostring(&configfile);
            if let Ok(json) = readResult.as_ref() {
                let path = PathBuf::from(&configfile)
                    .parent()
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                self.config = Config::builder()
                    .read_config(json)
                    .unwrap()
                    .build(Some(&path));
                self.loaded = true;
            }
        }

        true
    }

    /*
     * This function is called when the plugin is unloaded
     */
    fn on_unload(&mut self) -> bool {
        if self.loaded {
            if removeConnector().is_ok() {
                if let Some(connector) = self.connector.as_ref() {
                    let connRef = connector.as_ref();
                    if let Ok(client) = connRef {
                        async_std::task::block_on(async {
                            let _ = client.as_tiberius_pool().get().await.unwrap();
                        });
                    }
                }
                self.loaded = false;
            }
        }

        true
    }

    /*
     * This function returns the domain of the plugin
     */
    fn getDomain(&mut self) -> &mut dyn IDomain {
        self
    }

    /*
     * This function is used to setup the domain
     */
    fn domainSetup(&mut self, _path: Option<&str>, protocol: &Protocol) {
        self.request = Some(BuildDatabaseRequestHandler(protocol));
    }

    /*
     * This function returns the status of the plugin
     */
    fn isLoaded(&self) -> bool {
        self.loaded
    }
}

impl IDataSource for MolgenDb {
    /*
        This function applies the domain of the plugin
    */
    #[named]
    fn apply(&mut self, _user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("MolgenDB::".to_string() + function_name!())],
        );

        let request = self.getRequest();
        let operation = request.getOperation();

        // #[cfg(feature = "support_cache")]
        // let ref systemuser = Infrastructure::MainSetup::MainConfigFactory::getConfig().systemuser;
        #[cfg(feature = "support_cache")]
        static INSTANCE: OnceLock<SingletonReader<AggregatedPatientsResultData>> = OnceLock::new();
        #[cfg(feature = "support_cache")]
        register_dataset_changed(&INSTANCE, _user);

        match operation {
            KindOfOperation::Load => {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let _entered = rt.enter();
                let mut connectorResult = establishConnector(&self.config);
                if let Ok(connector) = connectorResult.as_mut() {
                    #[cfg(feature = "support_cache")]
                    let response = LoadResponse::LoadResponse::build(
                        &INSTANCE,
                        connector,
                        &self.config,
                        request.to_box(),
                    );
                    #[cfg(feature = "no_cache_support")]
                    let response = LoadResponse::LoadResponse::build(
                        connector,
                        &self.config,
                        request.to_box(),
                    );
                    return Ok(Box::new(response));
                } else if let Err(err) = connectorResult.as_ref() {
                    let error = welds::connections::Error::ColumnNotFound(err.to_string());
                    let response = ErrorResponse::build::<welds::connections::Error>(&error, None);
                    return Ok(Box::new(response));
                }
            }
            KindOfOperation::Save => {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let _entered = rt.enter();
                let mut connectorResult = establishConnector(&self.config);
                if let Ok(connector) = connectorResult.as_mut() {
                    #[cfg(feature = "support_cache")]
                    let response = SaveResponse::SaveResponse::build(
                        &INSTANCE,
                        connector,
                        &self.config,
                        request.to_box(),
                    );
                    #[cfg(feature = "no_cache_support")]
                    let response = SaveResponse::SaveResponse::build(
                        connector,
                        &self.config,
                        request.to_box(),
                    );
                    return Ok(Box::new(response));
                } else if let Err(err) = connectorResult.as_ref() {
                    let error = welds::connections::Error::ColumnNotFound(err.to_string());
                    let response = ErrorResponse::build::<welds::connections::Error>(&error, None);
                    return Ok(Box::new(response));
                }
            }
            _ => unimplemented!(),
        }

        Err(anyhow::Error::new(
            welds::connections::Error::ColumnNotFound("Configuration setup failed".to_string()),
        ))
    }

    /*
        This function is used to get the request
    */
    fn getRequest(&self) -> &dyn IRequest {
        let request = self.request.as_ref().unwrap();
        request.as_ref()
    }

    /*
        Packed that in a boxed trait
    */
    fn to_src_box(&self) -> Box<dyn IDataSource> {
        let this = self.clone();
        Box::new(this)
    }
}

impl MolgenDb {
    pub(crate) fn new() -> Self {
        let this = MolgenDb::default();
        this
    }
}

/*
 * This function creates a new instance of the plugin
 */
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    let _ = prepareStartup();
    Box::new(MolgenDb::new())
}

/*
 * This macro is used to declare the plugin
 */
declare_plugin!(CreatePlugin);
