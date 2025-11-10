//! # MolgenDB Plugin
//!
//! This module implements the `MolgenDb` struct, which serves as a plugin for interacting with a MolgenDB database via a Microsoft SQL Server backend.
//!
//! ## Features
//! - Implements plugin lifecycle management (`IPlugin` trait).
//! - Supports dynamic loading and unloading of configuration and database connections.
//! - Provides domain, operation, and data source interfaces for integration with the host application.
//! - Handles database operations such as Load and Save via asynchronous connectors.
//!
//! ## Main Components
//! - `MolgenDb`: The main struct representing the plugin, holding configuration, request, and connector state.
//! - Trait Implementations:
//!   - `IDynamic`: Enables dynamic casting.
//!   - `Clone`: Custom clone logic for deep copying requests and connectors.
//!   - `IOperation`, `IDomain`, `IPlugin`, `IDataSource`: Provide the necessary interfaces for plugin operation and integration.
//!
//! ## Usage
//! - Use `CreatePlugin()` to instantiate a new plugin instance.
//! - The plugin lifecycle is managed via `on_load` and `on_unload` methods.
//! - Database operations are dispatched based on the request's operation kind (Load, Save, etc.).
//!
//! ## Safety
//! - `MolgenDb` is marked as `Send` and `Sync` for safe concurrent usage.
//!
//! ## Extensibility
//! - The module is structured for extension, with submodules for data access, filtering, transformation, and response handling.
//!
//! ## Macros
//! - Uses `declare_plugin!` macro to register the plugin with the host application.
#![allow(non_snake_case)]

use function_name::named;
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
pub mod Test;
pub(crate) mod Transformation;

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
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        self.to_op_box().apply()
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
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("MolgenDB::".to_string() + function_name!())],
        );

        let request = self.getRequest();
        let operation = request.getOperation();
        match operation {
            KindOfOperation::Load => {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let _entered = rt.enter();
                let mut connectorResult = establishConnector(&self.config);
                if let Ok(connector) = connectorResult.as_mut() {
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
