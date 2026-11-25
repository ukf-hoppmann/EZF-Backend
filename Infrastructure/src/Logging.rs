use std::fs;
use std::path::Path;
use log4rs::{
    append::{
        console::ConsoleAppender,
        rolling_file::{
            policy::compound::{
                roll::fixed_window::FixedWindowRoller,
                trigger::size::SizeTrigger,
                CompoundPolicy,
            },
            RollingFileAppender,
        },
    },
    config::{ Appender, Config, Logger, Root },
    encode::pattern::PatternEncoder,
};
use rust_embed::RustEmbed;

const LOG_TEMPLATE: &str = "log4rs.tmp";
const DEFAULT_TRIGGER_SIZE_BYTES: u64 = 30 * 1024 * 1024;
const ROLLER_COUNT: u32 = 10;
const ROLLER_BASE: u32 = 1;
const LOG_PATTERN: &str =
    "{d(%Y-%m-%d %H:%M:%S.%f %z)} | Pid/Tid: {({P}):5.5}/{({I}):5.5} | {h({({l}):5.5})} | {m}{n}";

#[derive(RustEmbed)]
#[folder = "templates/log/config/"]
struct LogConfigAsset;

pub(crate) fn register_logger(
    logfilename: &str,
    logconfig: &str,
    outputpath: &str,
    level: &str
) -> bool {
    if create_config_from_template(logconfig, outputpath, logfilename, level) {
        return true;
    }

    create_default_config(level, outputpath, logfilename)
}

fn create_config_from_template(
    logconfig: &str,
    outputpath: &str,
    logfilename: &str,
    level: &str
) -> bool {
    let Some(resourcefile) = LogConfigAsset::get(LOG_TEMPLATE) else {
        return false;
    };
    let Ok(template) = String::from_utf8(resourcefile.data.into_owned()) else {
        return false;
    };

    let config = template
        .replace("%PATH%", outputpath)
        .replace("%LOGNAME%", logfilename)
        .replace("%LOGLEVEL%", level);

    if fs::write(logconfig, config).is_err() {
        return false;
    }

    let initialized = log4rs::init_file(logconfig, Default::default()).is_ok();
    let _ = fs::remove_file(logconfig);
    initialized
}

fn parse_level(level: &str) -> Option<log::LevelFilter> {
    match level.trim().to_ascii_lowercase().as_str() {
        "off" => Some(log::LevelFilter::Off),
        "info" => Some(log::LevelFilter::Info),
        "warn" => Some(log::LevelFilter::Warn),
        "error" => Some(log::LevelFilter::Error),
        "trace" => Some(log::LevelFilter::Trace),
        "debug" => Some(log::LevelFilter::Debug),
        _ => None,
    }
}

fn create_default_config(loglevel: &str, logoutput: &str, logfilename: &str) -> bool {
    let Some(level) = parse_level(loglevel) else {
        return false;
    };
    let trigger = Box::new(SizeTrigger::new(DEFAULT_TRIGGER_SIZE_BYTES));
    let roller_pattern = format!("{}/{}_{{}}.gz", logoutput, logfilename);
    let roller = match
        FixedWindowRoller::builder().base(ROLLER_BASE).build(&roller_pattern, ROLLER_COUNT)
    {
        Ok(roller) => Box::new(roller),
        Err(_) => {
            return false;
        }
    };
    let policy = Box::new(CompoundPolicy::new(trigger, roller));
    let logfile = Path::new(logoutput).join(format!("{}.log", logfilename));
    let appender = match
        RollingFileAppender::builder()
            .encoder(Box::new(PatternEncoder::new(LOG_PATTERN)))
            .build(logfile, policy)
    {
        Ok(appender) => appender,
        Err(_) => {
            return false;
        }
    };
    let stdout = ConsoleAppender::builder()
        .encoder(Box::new(PatternEncoder::new(LOG_PATTERN)))
        .build();
    let config = match
        Config::builder()
            .appender(Appender::builder().build("stdout", Box::new(stdout)))
            .appender(Appender::builder().build("Appender_log", Box::new(appender)))
            .logger(
                Logger::builder()
                    .appender("stdout")
                    .appender("Appender_log")
                    .additive(false)
                    .build(crate::LOGGER_TARGET, level)
            )
            .build(Root::builder().appender("stdout").appender("Appender_log").build(level))
    {
        Ok(config) => config,
        Err(_) => {
            return false;
        }
    };
    log4rs::init_config(config).is_ok()
}
