/// Prepares the application startup sequence by loading the main configuration
/// directly from `deployment/config.json`, initializing the global configuration
/// singleton, and registering the logger.
///
/// The main configuration is application/infrastructure data and is loaded
/// directly from the deployment configuration file.
use ApplicationConfig::MainConfigFactory;
use crate::Logging::register_logger as initialize_logging;
use ApplicationConfig::home_dir;
use ApplicationConfig::MainConfig;
use std::{ io, io::ErrorKind, path::PathBuf };

pub fn prepare_startup() -> Result<(), io::Error> {
    PluginHost::Factory::register_database_executor(
        crate::Datasource::DatabaseExecutor::execute_database_callback,
        crate::Datasource::DatabaseExecutor::free_database_callback_buffer
    ).map_err(|error| io::Error::new(ErrorKind::Other, error))?;

    let config_path = PathBuf::from(home_dir())
        .join("deployment")
        .join(crate::Datasource::PLUGIN_CONFIGFILE);

    let json = std::fs::read_to_string(&config_path).map_err(|error| {
        io::Error::new(
            ErrorKind::NotFound,
            format!("main configuration load failed ({}): {}", config_path.display(), error)
        )
    })?;

    let config = serde_json
        ::from_str::<MainConfig>(&json)
        .map_err(|error| {
            io::Error::new(
                ErrorKind::InvalidData,
                format!("main configuration parse failed ({}): {}", config_path.display(), error)
            )
        })?;

    let loglevel = config.loglevel.clone();
    MainConfigFactory::create_instance(&config);

    if register_logging(&loglevel) {
        Ok(())
    } else {
        Err(io::Error::new(ErrorKind::Other, "logger registration failed"))
    }
}

fn register_logging(loglevel: &str) -> bool {
    const LOGGER_CONFIG: &str = "srvlog4rs.yml";
    const OUTPUT_PATH: &str = "log";

    let root = home_dir();
    let log_config = format!("{root}/{LOGGER_CONFIG}");
    let log_output_path = format!("{root}/{OUTPUT_PATH}");

    let registered = initialize_logging(
        "backend",
        &log_config,
        &log_output_path,
        loglevel
    );

    log::debug!(target: crate::LOGGER_TARGET, "{} invoked ... [{}]", "register_logger", registered);

    registered
}
