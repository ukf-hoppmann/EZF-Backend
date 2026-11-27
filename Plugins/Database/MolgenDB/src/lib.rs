#![allow(non_snake_case)]
//! Microsoft SQL Server database plugin.
//!
//! MolgenDB is deliberately limited to the generic [`DatabaseContracts`] capability and the
//! MSSQL-specific connection/execution implementation. Application-specific models, filtering,
//! cache management and domain dispatch do not belong in this plugin.

mod tests;
mod database;
mod GenericDatabase;

use DatabaseContracts::{ DatabaseError, DatabaseRequest, DatabaseResponse };
use crate::database::{ Config, MssqlConnector };
use PluginContracts::{
    declare_plugin,
    ApiContract::{ PluginCancellation, PluginHostServices, PluginKind, PluginManifest },
    IPlugin::IPlugin,
};

pub struct MolgenDb {
    loaded: bool,
    config: Config,
    runtime: Option<tokio::runtime::Runtime>,
    connector: MssqlConnector,
}

impl Default for MolgenDb {
    fn default() -> Self {
        Self {
            loaded: false,
            config: Config::default(),
            runtime: None,
            connector: MssqlConnector::default(),
        }
    }
}

impl Clone for MolgenDb {
    fn clone(&self) -> Self {
        // `to_box()` creates an independent plugin value; the runtime must never be shared
        // across plugin instances or moved across a dynamic-library unload boundary.
        Self {
            // An independent plugin clone cannot safely inherit the live runtime. Treat it as a
            // fresh, not-yet-loaded instance rather than exposing `loaded == true` without a runtime.
            loaded: false,
            config: self.config.clone(),
            runtime: None,
            // A clone represents an independent plugin instance and must never inherit a pool.
            connector: MssqlConnector::default(),
        }
    }
}

impl IPlugin for MolgenDb {
    fn execute_database(
        &self,
        request: DatabaseRequest,
        cancellation: &PluginCancellation
    ) -> Result<DatabaseResponse, DatabaseError> {
        let runtime = self.runtime
            .as_ref()
            .ok_or_else(||
                DatabaseError::new(
                    DatabaseContracts::DatabaseErrorKind::Connection,
                    "MolgenDB Tokio runtime is not initialized"
                )
            )?;

        if cancellation.is_cancelled() {
            return Err(
                DatabaseError::new(
                    DatabaseContracts::DatabaseErrorKind::Query,
                    "MolgenDB request cancelled"
                )
            );
        }
        let request_id = PluginContracts::ApiContract::current_request_correlation_id();
        let result = GenericDatabase::execute(
            &self.config,
            request,
            request_id,
            runtime,
            cancellation,
            &self.connector
        );
        if cancellation.is_cancelled() && result.is_ok() {
            return Err(
                DatabaseError::new(
                    DatabaseContracts::DatabaseErrorKind::Query,
                    "MolgenDB request cancelled"
                )
            );
        }
        result
    }

    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "MolgenDB".to_owned()
    }

    fn manifest(&self) -> PluginManifest {
        PluginManifest::new(self.name(), env!("CARGO_PKG_VERSION"), PluginKind::DataSource)
            .with_description(
                "Provides the configured MolgenDB database capability to domain plugins."
            )
    }

    fn on_load(&mut self) -> bool {
        self.loaded
    }

    fn on_load_with_host(&mut self, host_services: &PluginHostServices) -> bool {
        if self.loaded {
            return true;
        }

        let raw = std::env::var("EZF_DB_TIMING").unwrap_or_default();
        let enabled = matches!(raw.trim(), "1" | "true" | "yes" | "on");
        log::info!(
            target: "MolgenDB_TIMING",
            "DB_TIMING_CONFIG component=MolgenDB enabled={} env_present={}",
            enabled,
            !raw.is_empty(),
        );

        let Some(plugin_directory) = host_services.plugin_directory() else {
            log::error!("Internal MolgenDb::on_load -> plugin directory was not supplied by host");
            return false;
        };
        let absolute_path = plugin_directory.join("config.json");

        let Some(configfile) = absolute_path.to_str() else {
            log::error!("Internal MolgenDb::on_load -> config path is not valid UTF-8");
            return false;
        };

        let read_result = std::fs::read_to_string(configfile).map_err(|error| error.to_string());
        let Ok(json) = read_result.as_ref() else {
            log::error!("Internal MolgenDb::on_load -> failed to read config file: {}", configfile);
            return false;
        };

        let path = plugin_directory.to_string_lossy().to_string();

        match Config::builder().read_config(json) {
            Ok(builder) => {
                let runtime = match tokio::runtime::Runtime::new() {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        log::error!(
                            "Internal MolgenDb::on_load -> failed to create Tokio runtime: {}",
                            error
                        );
                        return false;
                    }
                };

                self.config = builder.build(Some(&path));
                self.runtime = Some(runtime);
                self.loaded = true;
                true
            }
            Err(err) => {
                log::error!("Internal MolgenDb::on_load -> failed to parse config: {}", err);
                false
            }
        }
    }

    fn on_unload(&mut self, _cancellation: &PluginCancellation) -> bool {
        if !self.loaded {
            return true;
        }

        if let Err(error) = self.connector.remove() {
            log::error!(
                "Internal MolgenDb::on_unload -> failed to close MSSQL connector: {}",
                error
            );
            return false;
        }

        // PluginHost guarantees quiescing before this callback. No database operation can still
        // hold a clone of the MSSQL client or be executing on the runtime at this point. Dropping
        // the runtime here therefore joins its worker threads while the DLL is still loaded.
        drop(self.runtime.take());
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

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(MolgenDb::new())
}

declare_plugin!(CreatePlugin);
