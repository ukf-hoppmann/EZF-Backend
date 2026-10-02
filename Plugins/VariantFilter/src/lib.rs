#![allow(non_snake_case)]
/// Plugin implementation for variant filtering operations within the EZF-Backend system.
///
/// `VariantFilter` exposes its functionality through the framework-neutral endpoint contract.
///
/// # Fields
///
/// * `loaded` - Boolean flag indicating whether the plugin has been successfully loaded
///
/// # Features
///
/// * **Thread-safe**: Implements `Send` and `Sync` traits for concurrent usage
/// * **Cloneable**: Clones the plugin lifecycle state
/// * **Endpoint-driven**: Exposes plugin-local Application services and a Molgen database adapter
///   without adding new global protocol functions
///
/// # Usage
///
/// The plugin is instantiated via the side-effect-free `CreatePlugin()` factory. REST metadata and
/// handlers are exported through the framework-neutral plugin contract, while Rocket and
/// authentication remain in `UserApi`.
mod Api;
mod Adapters;
mod Support;
pub mod Entities;
pub mod Domain;
pub mod Application;

use crate::Application::cache::{ SnvCacheStore, shared_snv_cache };
use PluginContracts::{
    IPlugin::IPlugin,
    ApiContract::{
        PluginCancellation,
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginLifecycleError,
        PluginManifest,
        PluginSessionContext,
        PluginHostServices,
        PluginDatabaseCapability,
    },
    declare_plugin,
};

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub struct VariantFilter {
    loaded: bool,
    database_executor: Option<PluginDatabaseCapability>,
}

pub type VariantFilterPlugin = VariantFilter;

unsafe impl Send for VariantFilter {}
unsafe impl Sync for VariantFilter {}

impl Clone for VariantFilter {
    fn clone(&self) -> Self {
        Self {
            loaded: self.loaded,
            database_executor: self.database_executor,
        }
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
        self.loaded = true;
        self.loaded
    }

    fn on_load_with_host(&mut self, host_services: &PluginHostServices) -> bool {
        self.database_executor = host_services.database;
        self.on_load()
    }

    fn on_unload(&mut self, _cancellation: &PluginCancellation) -> bool {
        self.loaded = false;
        self.database_executor = None;
        !self.loaded
    }

    fn on_session_closed(
        &self,
        context: &PluginSessionContext,
        cancellation: &PluginCancellation
    ) -> Result<(), PluginLifecycleError> {
        if cancellation.is_cancelled() {
            return Err(PluginLifecycleError::new(
                "plugin_cancelled",
                "plugin session cleanup cancelled"
            ));
        }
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

    fn isLoaded(&self) -> bool {
        self.loaded
    }

    fn manifest(&self) -> PluginManifest {
        Api::manifest()
    }

    fn handle_endpoint(
        &self,
        request: PluginEndpointRequest,
        cancellation: &PluginCancellation
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        if cancellation.is_cancelled() {
            return Err(PluginEndpointError::new(
                499,
                "plugin_cancelled",
                "plugin call cancelled",
                None
            ));
        }
        PluginContracts::ApiContract::with_database_executor(self.database_executor, ||
            Api::handle(request)
        )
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
