#![allow(non_snake_case)]
/// A plugin implementation for variant filtering operations within the EZF-Backend system.
///
/// The `VariantFilter` struct serves as the main entry point for variant filtering functionality,
/// implementing the `IPlugin` and `IDomain` interfaces. It manages the lifecycle of filtering
/// operations and coordinates with the underlying database or operation handlers based on the
/// configured access type.
///
/// # Fields
///
/// * `loaded` - Boolean flag indicating whether the plugin has been successfully loaded
/// * `database` - String identifier for the database configuration used by this plugin
/// * `operation` - Optional boxed operation handler that executes the actual filtering logic
///
/// # Features
///
/// * **Thread-safe**: Implements `Send` and `Sync` traits for concurrent usage
/// * **Cloneable**: Provides custom `Clone` implementation that properly handles operation cloning
/// * **Dynamic typing**: Supports downcasting via the `IDynamic` interface
/// * **Protocol-driven**: Configures operations through `Protocol` definitions supporting both
///   database and file-based access types
///
/// # Usage
///
/// The plugin is instantiated via the side-effect-free `CreatePlugin()` factory. Runtime
/// configuration is initialized in `on_load()`, while `domainSetup()` creates a request-local
/// operation handler. REST metadata and handlers are exported through the framework-neutral
/// plugin contract; Rocket and authentication remain in `UserApi`.
mod Api;
mod Operations;
mod Functions;
pub mod Domain;
pub mod Application;

use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfDataAccessType;
use Functions::FunctionFactory;
use Infrastructure::MainSetup::prepareStartup;
use Operations::BuildOperationHandler;
use crate::Application::cache::{ SnvCacheStore, shared_snv_cache };
use UseCases::{
    Interfaces::{
        IDomain::IDomain,
        IOperation::IOperation,
        IPlugin::IPlugin,
        IResponse::IResponse,
    },
    Plugin::ApiContract::{
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginLifecycleError,
        PluginManifest,
        PluginSessionContext,
    },
    Protocol::Builder::Protocol,
    declare_plugin,
};
use function_name::named;
use std::{ any::Any, io::{ Error, ErrorKind } };

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub struct VariantFilter {
    loaded: bool,
    database: String,
    operation: Option<Box<dyn IOperation>>,
}

pub type VariantFilterPlugin = VariantFilter;

unsafe impl Send for VariantFilter {}
unsafe impl Sync for VariantFilter {}

impl Clone for VariantFilter {
    fn clone(&self) -> Self {
        Self {
            loaded: self.loaded,
            database: self.database.clone(),
            operation: self.operation.as_ref().map(|operation| operation.to_op_box()),
        }
    }
}

impl IDynamic for VariantFilter {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IPlugin for VariantFilter {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "VariantFilter".to_owned()
    }

    fn on_load(&mut self) -> bool {
        self.loaded = prepareStartup().is_ok();
        self.loaded
    }

    fn on_unload(&mut self) -> bool {
        self.loaded = false;
        !self.loaded
    }

    fn on_session_closed(
        &mut self,
        context: &PluginSessionContext
    ) -> Result<(), PluginLifecycleError> {
        if context.session_id.trim().is_empty() {
            return Err(
                PluginLifecycleError::new(
                    "variant_filter_session_id_missing",
                    "VariantFilter cannot clear a cache without an opaque session identifier"
                )
            );
        }

        shared_snv_cache()
            .clear(&context.session_id)
            .map_err(|error| {
                PluginLifecycleError::new(
                    "variant_filter_session_cache_cleanup_failed",
                    error.to_string()
                )
            })
    }

    fn getDomain(&mut self) -> &mut dyn IDomain {
        self
    }

    fn domainSetup(&mut self, path: Option<&str>, protocol: &Protocol) {
        if protocol.accesstype == KindOfDataAccessType::DATABASE {
            let paramsRef = protocol.params.split_once('|');
            if let Some(params) = paramsRef {
                self.database = params.0.to_string();

                let plugin_dir = UseCases::GetPluginDatabaseConfigPath(&self.database)
                    .to_string_lossy()
                    .to_string();

                let _ = UseCases::Plugin::Factory
                    ::load_plugin_if_missing(&self.database, &plugin_dir)
                    .is_ok();

                let _ = UseCases::Plugin::Factory::with_plugin_by_name(&self.database, |plugin| {
                    if plugin.isLoaded() {
                        let mut protocol = protocol.clone();
                        protocol.params = params.1.to_string();
                        plugin.domainSetup(None, &protocol);
                    }
                });
            }
        } else {
            let operation = BuildOperationHandler(path, protocol);
            self.operation = Some(operation);
        }
    }

    fn isLoaded(&self) -> bool {
        self.loaded
    }

    fn buildProtocol(&mut self, function: &str, params: &str) -> Protocol {
        FunctionFactory::CreateProtocol(function, params)
    }

    fn manifest(&self) -> PluginManifest {
        Api::manifest()
    }

    fn handle_endpoint(
        &mut self,
        request: PluginEndpointRequest
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        Api::handle(self, request)
    }
}

impl IDomain for VariantFilter {
    #[named]
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("VariantFilter::".to_string() + function_name!())]
        );

        match self.operation.as_mut() {
            Some(operation) => operation.apply(user),
            None =>
                Err(
                    Error::new(
                        ErrorKind::Other,
                        "VariantFilter domainSetup() was not called"
                    ).into()
                ),
        }
    }

    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        self.operation.as_ref().map(|operation| operation.to_op_box())
    }
}

impl VariantFilter {
    pub(crate) fn new() -> Self {
        Self::default()
    }
}

#[must_use]
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(VariantFilter::new())
}

declare_plugin!(CreatePlugin);
