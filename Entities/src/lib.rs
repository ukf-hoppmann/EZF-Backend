#![allow(non_snake_case)]

use function_name::named;

pub mod Data;
pub mod Interfaces;
pub mod Repositories;

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

#[named]
pub fn register_test_logger() -> bool {
    let ROOT: &'static str = Common::Helper::Functions::getCurrentTargetDir();
    const LOGGERCONFIG: &'static str = "srvlog4rs.yml";
    const OUTPUTPATH: &'static str = "log";
    const LOGLEVEL: &'static str = "debug";

    let log_config = format!("{}/{}", ROOT, LOGGERCONFIG);
    let log_outputpath = format!("{}/{}", ROOT, OUTPUTPATH);
    let log_level = LOGLEVEL;

    let registered = Common::Helper::Functions::RegisterLogger(
        "test_logging",
        &log_config,
        &log_outputpath,
        log_level,
    );

    Common::Logging::Logger::Log::Dump(
        "{} invoked ... [{}]",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[function_name!(), &registered.to_string()],
    );

    registered
}
