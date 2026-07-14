#![allow(non_snake_case)]

/// Registers a logger with the specified log level.
///
/// This function initializes the logging system by locating the logger configuration
/// file and output path relative to the home directory, then registers the logger
/// using the provided log level.
///
/// # Arguments
///
/// * `loglevel` - A string slice that specifies the desired log level (e.g., `"debug"`, `"info"`, `"warn"`, `"error"`).
///
/// # Returns
///
/// * `bool` - Returns `true` if the logger was successfully registered, `false` otherwise.
///
/// # Example
///
/// ```rust
/// let success = registerLogger("debug");
/// assert!(success);
/// ```
///
/// # Notes
///
/// The function expects a `srvlog4rs.yml` configuration file in the home directory
/// and will write log output to a `log` subdirectory within the home directory.
pub mod Data;
pub mod Interfaces;
pub mod Repositories;

use Common::Logging::LogConstants::VALUE_DEF_LOGFILENAME;

pub fn registerLogger(loglevel: &str) -> bool {
    let root = Common::Helper::Functions::getHomeDir();
    const LOGGER_CONFIG: &str = "srvlog4rs.yml";
    const OUTPUT_PATH: &str = "log";

    let log_config = format!("{root}/{LOGGER_CONFIG}");
    let log_output_path = format!("{root}/{OUTPUT_PATH}");

    let registered = Common::Helper::Functions::RegisterLogger(
        VALUE_DEF_LOGFILENAME,
        &log_config,
        &log_output_path,
        loglevel
    );

    Common::Logging::Logger::Log::Dump(
        "{} invoked ... [{}]",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &["registerLogger", &registered.to_string()]
    );

    registered
}
