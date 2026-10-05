/// External crate `byte_unit` is used for parsing and formatting byte sizes in a human-readable way.
extern crate byte_unit;

use crate::Helper::Environment::CommandLine;
use crate::Helper::Functions;
use crate::Logging::LogConstants;
use byte_unit::Byte;
use dyn_fmt::AsStrFormatExt;
use log::{ debug, error, info, trace, warn, LevelFilter };
use log4rs::append::console::ConsoleAppender;
use log4rs::append::rolling_file::policy::compound::{
    roll::fixed_window::FixedWindowRoller,
    trigger::size::SizeTrigger,
    CompoundPolicy,
};
use log4rs::append::rolling_file::RollingFileAppender;
use log4rs::config::{ Appender, Logger, Root };
use log4rs::encode::pattern::PatternEncoder;
use log4rs::Config;
use std::fs;

const LOGTEMPLATE: &str = "log4rs.tmp";
const DEFAULT_TRIGGER_SIZE_BYTES: u64 = 30 * 1024 * 1024;
const ROLLER_COUNT: u32 = 10;
const ROLLER_BASE: u32 = 1;
const LOGPATTERN: &str =
    "{d(%Y-%m-%d %H:%M:%S.%f %z)} | Pid/Tid: {({P}):5.5}/{({I}):5.5} | {h({({l}):5.5})} | {m}{n}";

pub struct Log {}

impl Log {
    pub fn RegisterLogger(args: &Vec<String>) -> bool {
        let mut commandline = CommandLine::new();
        commandline.ParseArgs(args.to_vec(), default_logger_args());

        let loglevel = commandline.ArgAsString(String::from(LogConstants::PARAM_LOGLEVEL));
        let logconfig = commandline.ArgAsString(String::from(LogConstants::PARAM_SERVER_LOGCONFIG));
        let logoutput = commandline.ArgAsString(
            String::from(LogConstants::PARAM_SERVER_LOGOUTPUTPATH)
        );
        let logfilename = commandline.ArgAsString(
            String::from(LogConstants::PARAM_SERVER_LOGFILENAME)
        );

        if create_config_from_template(&logconfig, &logoutput, &logfilename, &loglevel) {
            return true;
        }

        Log::CreateDefaultConfig(&loglevel, &logoutput, &logfilename)
    }

    pub fn Dump(fmt: &str, target: &'static str, level: LevelFilter, args: &[&str]) {
        if level == LevelFilter::Off {
            return;
        }

        let msg = fmt.format(args);

        match level {
            LevelFilter::Info => info!(target: target, "{}", msg),
            LevelFilter::Warn => warn!(target: target, "{}", msg),
            LevelFilter::Error => error!(target: target, "{}", msg),
            LevelFilter::Trace => trace!(target: target, "{}", msg),
            LevelFilter::Debug => debug!(target: target, "{}", msg),
            LevelFilter::Off => {}
        }
    }

    pub fn Print(fmt: &'static str, level: LevelFilter, args: &[&str]) {
        Self::Dump(fmt, "stdout", level, args);
    }

    pub fn GetLevel(level: &str) -> Option<LevelFilter> {
        match level.trim().to_ascii_lowercase().as_str() {
            "off" => Some(LevelFilter::Off),
            "info" => Some(LevelFilter::Info),
            "warn" => Some(LevelFilter::Warn),
            "error" => Some(LevelFilter::Error),
            "trace" => Some(LevelFilter::Trace),
            "debug" => Some(LevelFilter::Debug),
            _ => None,
        }
    }

    fn CreateDefaultConfig(loglevel: &str, logoutput: &str, logfilename: &str) -> bool {
        let Some(level) = Log::GetLevel(loglevel) else {
            return false;
        };

        let trigger_size = Byte::parse_str("30.00 MB", true)
            .map(|byte| byte.as_u64())
            .unwrap_or(DEFAULT_TRIGGER_SIZE_BYTES);
        let trigger = Box::new(SizeTrigger::new(trigger_size));

        let roller_pattern = format!("{}/{}_{{}}.gz", logoutput, logfilename);
        let roller = match
            FixedWindowRoller::builder().base(ROLLER_BASE).build(&roller_pattern, ROLLER_COUNT)
        {
            Ok(roller) => Box::new(roller),
            Err(_) => {
                return false;
            }
        };

        let compound_policy = Box::new(CompoundPolicy::new(trigger, roller));

        let logappender = match
            RollingFileAppender::builder()
                .encoder(Box::new(PatternEncoder::new(LOGPATTERN)))
                .build(format!("{}/{}.log", logoutput, logfilename), compound_policy)
        {
            Ok(appender) => appender,
            Err(_) => {
                return false;
            }
        };

        let stdout = ConsoleAppender::builder()
            .encoder(Box::new(PatternEncoder::new(LOGPATTERN)))
            .build();

        let config = match
            Config::builder()
                .appender(Appender::builder().build("stdout", Box::new(stdout)))
                .appender(Appender::builder().build("Appender_log", Box::new(logappender)))
                .logger(
                    Logger::builder().appender("Appender_log").build(LogConstants::LOGGERDEF, level)
                )
                .build(Root::builder().appender("stdout").build(level))
        {
            Ok(config) => config,
            Err(_) => {
                return false;
            }
        };

        log4rs::init_config(config).is_ok()
    }
}

fn default_logger_args() -> String {
    format!(
        "{}={};{}={};{}={};{}={}",
        LogConstants::PARAM_SERVER_LOGCONFIG,
        LogConstants::VALUE_DEF_SERVER_LOGCFGFILE,
        LogConstants::PARAM_SERVER_LOGOUTPUTPATH,
        LogConstants::VALUE_DEF_SERVER_LOGOUTPUTPATH,
        LogConstants::PARAM_SERVER_LOGFILENAME,
        LogConstants::VALUE_DEF_LOGFILENAME,
        LogConstants::PARAM_LOGLEVEL,
        LogConstants::VALUE_DEF_LOGLEVEL
    )
}

fn create_config_from_template(
    logconfig: &str,
    logoutput: &str,
    logfilename: &str,
    loglevel: &str
) -> bool {
    let Some(resourcefile) = super::Templates::LogConfigAsset::get(LOGTEMPLATE) else {
        return false;
    };

    let Ok(log4template) = String::from_utf8(resourcefile.data.into_owned()) else {
        return false;
    };

    let log4rs_config = log4template
        .replace("%PATH%", logoutput)
        .replace("%LOGNAME%", logfilename)
        .replace("%LOGLEVEL%", loglevel);

    let wrote_config = Functions::writefilefromstring(logconfig, &log4rs_config).is_ok();
    if !wrote_config {
        return false;
    }

    let initialized = log4rs::init_file(logconfig, Default::default()).is_ok();
    let _ = fs::remove_file(logconfig);

    initialized
}
