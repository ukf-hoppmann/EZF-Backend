/// Prepares the application startup sequence by loading the main configuration
/// directly from `deployment/config.json`, initializing the global configuration
/// singleton, and registering the logger.
///
/// The main configuration is application/infrastructure data and is loaded
/// directly from the deployment configuration file.
use Common::Configuration::MainConfigFactory;
use Common::{
    Helper::Functions::{ getHomeDir, readfiletostring },
    Logging::{ Logger::Log, LogConstants },
};
use Entities::Data::ConfigCore::MainConfig;
use std::{ io, io::ErrorKind, path::PathBuf };

pub fn prepare_startup() -> Result<(), io::Error> {
    PluginHost::Factory::register_database_executor(
        crate::Datasource::DatabaseExecutor::execute_database_callback,
        crate::Datasource::DatabaseExecutor::free_database_callback_buffer
    ).map_err(|error| io::Error::new(ErrorKind::Other, error))?;

    let config_path = PathBuf::from(getHomeDir())
        .join("deployment")
        .join(crate::Datasource::PLUGIN_CONFIGFILE);

    let json = readfiletostring(&config_path).map_err(|error| {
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

    if register_logger(&loglevel) {
        Ok(())
    } else {
        Err(io::Error::new(ErrorKind::Other, "logger registration failed"))
    }
}

fn register_logger(loglevel: &str) -> bool {
    const LOGGER_CONFIG: &str = "srvlog4rs.yml";
    const OUTPUT_PATH: &str = "log";

    let root = getHomeDir();
    let log_config = format!("{root}/{LOGGER_CONFIG}");
    let log_output_path = format!("{root}/{OUTPUT_PATH}");

    let registered = Common::Helper::Functions::RegisterLogger(
        LogConstants::VALUE_DEF_LOGFILENAME,
        &log_config,
        &log_output_path,
        loglevel
    );

    Log::Dump(
        "{} invoked ... [{}]",
        LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &["register_logger", &registered.to_string()]
    );

    registered
}
