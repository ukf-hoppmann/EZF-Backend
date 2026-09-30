#![allow(non_snake_case)]
//! Microsoft SQL Server database plugin.
//!
//! MolgenDB is deliberately limited to the generic [`DatabaseContracts`] capability and the
//! MSSQL-specific connection/execution implementation. Application-specific models, filtering,
//! cache management and domain dispatch do not belong in this plugin.

mod GenericDatabase;

use DatabaseContracts::{ DatabaseError, DatabaseRequest, DatabaseResponse };
use Common::Database::{ MsSql::Config::MsSqlConfig::Config, MsSqlWorker::removeConnector };
use PluginContracts::{
    declare_plugin,
    ApiContract::{ PluginHostServices, PluginKind, PluginManifest },
    IPlugin::IPlugin,
};

static TOKIO_RUNTIME: std::sync::OnceLock<anyhow::Result<tokio::runtime::Runtime>> = std::sync::OnceLock::new();

fn runtime() -> anyhow::Result<&'static tokio::runtime::Runtime> {
    TOKIO_RUNTIME.get_or_init(|| tokio::runtime::Runtime::new().map_err(anyhow::Error::from))
        .as_ref()
        .map_err(|err| anyhow::anyhow!("Failed to create Tokio runtime for MolgenDB plugin: {err}"))
}

#[repr(C)]
#[repr(align(1))]
#[derive(Default, Clone)]
pub struct MolgenDb {
    loaded: bool,
    config: Config,
}

impl IPlugin for MolgenDb {
    fn execute_database(
        &mut self,
        request: DatabaseRequest
    ) -> Result<DatabaseResponse, DatabaseError> {
        let runtime = runtime().map_err(|error| {
            DatabaseError::new(DatabaseContracts::DatabaseErrorKind::Connection, error.to_string())
        })?;

        GenericDatabase::execute(&self.config, request, runtime)
    }

    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "MolgenDB".to_owned()
    }

    fn manifest(&self) -> PluginManifest {
        PluginManifest::new(self.name(), env!("CARGO_PKG_VERSION"), PluginKind::DataSource)
    }

    fn on_load(&mut self) -> bool {
        self.loaded
    }

    fn on_load_with_host(&mut self, host_services: &PluginHostServices) -> bool {
        if self.loaded {
            return true;
        }

        let Some(plugin_directory) = host_services.plugin_directory() else {
            log::error!("Internal MolgenDb::on_load -> plugin directory was not supplied by host");
            return false;
        };
        let absolute_path = plugin_directory.join("config.json");

        let Some(configfile) = absolute_path.to_str() else {
            log::error!("Internal MolgenDb::on_load -> config path is not valid UTF-8");
            return false;
        };

        let read_result = Common::Helper::Functions::readfiletostring(configfile);
        let Ok(json) = read_result.as_ref() else {
            log::error!("Internal MolgenDb::on_load -> failed to read config file: {}", configfile);
            return false;
        };

        let path = plugin_directory.to_string_lossy().to_string();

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

        if let Err(error) = removeConnector() {
            log::error!(
                "Internal MolgenDb::on_unload -> failed to close MSSQL connector: {}",
                error
            );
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

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(MolgenDb::new())
}

declare_plugin!(CreatePlugin);
