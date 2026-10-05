#![allow(non_snake_case)]

//! ProcessTracker plugin entry point.
//!
//! The plugin exposes its application services through the framework-neutral
//! endpoint contract implemented by `Api`.

mod Api;
mod Adapters;
mod Entities;
mod Application;
mod Support;

use PluginContracts::{
    IPlugin::IPlugin,
    ApiContract::{
        PluginCancellation,
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginHostServices,
        PluginManifest,
        PluginDatabaseCapability,
    },
    declare_plugin,
};

#[repr(C)]
#[repr(align(1))]
#[derive(Default, Clone)]
pub(crate) struct ProcessTracker {
    loaded: bool,
    database_executor: Option<PluginDatabaseCapability>,
}

unsafe impl Send for ProcessTracker {}
unsafe impl Sync for ProcessTracker {}

impl IPlugin for ProcessTracker {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "ProcessTracker".to_string()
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

impl ProcessTracker {
    pub(crate) fn new() -> Self {
        Self::default()
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(ProcessTracker::new())
}

declare_plugin!(CreatePlugin);
