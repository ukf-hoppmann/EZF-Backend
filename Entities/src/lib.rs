#![allow(non_snake_case)]

use function_name::named;
use Common::Logging::LogConstants::VALUE_DEF_LOGFILENAME;

pub mod Data;
pub mod Interfaces;
pub mod Protocol;
pub mod Repositories;

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

#[named]
pub fn register_test_logger(loglevel: &'static str) -> bool {
    let ROOT: &'static str = Common::Helper::Functions::getCurrentTargetDir();
    const LOGGERCONFIG: &'static str = "srvlog4rs.yml";
    const OUTPUTPATH: &'static str = "log";

    let log_config = format!("{}/{}", ROOT, LOGGERCONFIG);
    let log_outputpath = format!("{}/{}", ROOT, OUTPUTPATH);

    let registered = Common::Helper::Functions::RegisterLogger(
        VALUE_DEF_LOGFILENAME,
        &log_config,
        &log_outputpath,
        loglevel,
    );

    Common::Logging::Logger::Log::Dump(
        "{} invoked ... [{}]",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[function_name!(), &registered.to_string()],
    );

    registered
}
