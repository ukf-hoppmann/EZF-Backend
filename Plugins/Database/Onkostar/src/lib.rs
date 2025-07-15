#![allow(dead_code)]
#![allow(non_snake_case)]
//! # Onkostar Plugin
//!
//! This module provides the implementation of the `Onkostar` plugin, which integrates with a MySQL database
//! using the Welds ORM and provides dynamic plugin capabilities for the EZF-Backend system.
//!
//! ## Features
//! - Implements dynamic plugin loading and unloading
//! - Establishes and manages MySQL database connections
//! - Provides interfaces for domain, operation, data source, and plugin behaviors
//! - Supports configuration loading from external files
//! - Handles request and response processing for database operations
//!
//! ## Main Structures and Traits
//! - `Onkostar`: The main struct representing the plugin, implementing various interfaces such as `IPlugin`, `IDomain`, `IOperation`, `IDataSource`, and `IDynamic`.
//! - Implements `Send` and `Sync` for thread safety.
//! - Provides cloning capability for safe trait object usage.
//!
//! ## Key Functions
//! - `on_load`: Loads the plugin, reads configuration, and establishes a database connection.
//! - `on_unload`: Cleans up resources and closes the database connection.
//! - `apply`: Handles incoming requests and dispatches operations based on the request type.
//! - `CreatePlugin`: Factory function to create a new plugin instance.
//!
//! ## Usage
//! The plugin is declared using the `declare_plugin!` macro and can be dynamically loaded by the host application.
//!
//! ## Safety
//! Unsafe trait implementations are used for `Send` and `Sync` to allow the plugin to be used across threads.
//!
//! ## Modules
//! - `DataAccess`: Data access layer for the plugin.
//! - `InternalData`: Internal data structures and helpers.
//! - `LoadResponse`: Response builder for load operations.
//!
//! ## Dependencies
//! - Welds ORM for database interaction
//! - Common, Infrastructure, and UseCases crates for shared interfaces and utilities
//!
//! ## Note
//! This module is intended for internal use within the EZF-Backend plugin system.

use function_name::named;
use std::{any::Any, path::PathBuf, sync::Arc};
use welds::connections::mysql::MysqlClient;
use Common::{
    Database::{
        MySql::Config::MySqlConfig::Config,
        MySqlWorker::{establishConnector, removeConnector},
    },
    Helper::Functions::to_static_str,
    Interfaces::IDynamic::IDynamic,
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

pub(crate) mod DataAccess;
pub(crate) mod InternalData;
pub(crate) mod LoadResponse;

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub struct Onkostar {
    loaded: bool,
    config: Config,
    pub(crate) request: Option<Box<dyn IRequest>>,
    pub(crate) connector: Option<Arc<anyhow::Result<MysqlClient, welds::connections::Error>>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Onkostar {}
unsafe impl Sync for Onkostar {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for Onkostar {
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

impl Clone for Onkostar {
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

impl IOperation for Onkostar {
    /*
     * This function is used to apply the domain
     */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        self.to_src_box().apply()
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

impl IDomain for Onkostar {
    /*
        This function get the operation interface
    */
    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        Some(self.to_op_box())
    }

    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        self.to_op_box().apply()
    }
}

/*
 * This implementation is used to implement the IPlugin trait
*/
impl IPlugin for Onkostar {
    /*
     * This function returns the name of the plugin
     */
    fn name(&self) -> &'static str {
        to_static_str(KindOfDatabase::OnkoStar.to_string())
    }

    /*
     * This function is called when the plugin is loaded
     */
    fn on_load(&mut self) -> bool {
        let mut result = true;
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
                let connectionResult = establishConnector(&self.config);
                self.loaded = connectionResult.is_ok();
                self.connector = Some(Arc::new(connectionResult));
                result = result && self.loaded;
            }
        }

        result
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
                            client.as_sqlx_pool().close().await;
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

impl IDataSource for Onkostar {
    /*
        This function applies the domain of the plugin
    */
    #[named]
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("Onkostar::".to_string() + function_name!())],
        );

        let request = self.getRequest();
        let op = request.getOperation();
        match op {
            KindOfOperation::Load => {
                let connectorResult = Arc::clone(self.connector.as_ref().unwrap());
                if self.loaded && connectorResult.is_ok() {
                    let connectorRef = connectorResult.as_ref().as_ref().unwrap()
                        as *const MysqlClient
                        as *mut MysqlClient;
                    if let Some(connector) = unsafe { connectorRef.as_mut() } {
                        let response = LoadResponse::LoadResponse::build(
                            connector,
                            &self.config,
                            request.to_box(),
                        );
                        return Ok(Box::new(response));
                    }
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

impl Onkostar {
    pub(crate) fn new() -> Self {
        let this = Onkostar::default();
        this
    }
}

/*
 * This function creates a new instance of the plugin
 */
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    let _ = prepareStartup();
    Box::new(Onkostar::new())
}

/*
 * This macro is used to declare the plugin
 */
declare_plugin!(CreatePlugin);
