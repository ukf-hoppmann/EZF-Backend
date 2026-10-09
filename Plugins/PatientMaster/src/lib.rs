#![allow(non_snake_case)]

//! Patient master data plugin entry point.
//!
//! The plugin exposes its application services through the framework-neutral
//! endpoint contract implemented by `Api`.
/// This plugin manages patient master data and provides endpoints for interacting with it.
/// It ensures that patient information is consistently maintained and accessible through well-defined API endpoints.
/// # Overview
///
/// The `PatientMaster` plugin is responsible for managing patient master data within the system.
/// It provides endpoints for creating, reading, updating, and deleting patient records, ensuring data consistency and integrity.
/// The plugin ensures that all interactions with patient data are performed in a consistent and secure manner.
/// It also provides mechanisms for handling patient data securely and efficiently, supporting the overall integrity of the healthcare system.
/// Overall, the `PatientMaster` plugin plays a crucial role in maintaining the quality and reliability of patient data within the healthcare system.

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
pub(crate) struct PatientMaster {
    loaded: bool,
    database_executor: Option<PluginDatabaseCapability>,
}

unsafe impl Send for PatientMaster {}
unsafe impl Sync for PatientMaster {}

impl IPlugin for PatientMaster {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "PatientMaster".to_string()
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
            return Err(
                PluginEndpointError::new(499, "plugin_cancelled", "plugin call cancelled", None)
            );
        }
        PluginContracts::ApiContract::with_database_executor(self.database_executor, ||
            Api::handle(request)
        )
    }
}

impl PatientMaster {
    pub(crate) fn new() -> Self {
        Self::default()
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(PatientMaster::new())
}

declare_plugin!(CreatePlugin);
