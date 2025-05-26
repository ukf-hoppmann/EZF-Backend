/// External crate `byte_unit` is used for parsing and formatting byte sizes in a human-readable way.
///
/// This crate provides utilities to convert between bytes and larger units (KB, MB, GB, etc.),
/// as well as formatting byte sizes for display purposes.
///
/// For more information, see: https://docs.rs/byte_unit
extern crate byte_unit;
use crate::Helper::Environment::CommandLine;
use crate::Helper::Functions;
use crate::Logging::LogConstants;
use byte_unit::Byte;
use dyn_fmt::AsStrFormatExt;
use log::debug;
use log::error;
use log::info;
use log::trace;
use log::warn;
use log::LevelFilter;
use log4rs::append::console::ConsoleAppender;
use log4rs::append::rolling_file::policy::compound::CompoundPolicy;
use log4rs::append::rolling_file::policy::compound::{
    roll::fixed_window::FixedWindowRoller, trigger::size::SizeTrigger,
};
use log4rs::append::rolling_file::RollingFileAppender;
use log4rs::config::{Appender, Logger, Root};
use log4rs::encode::pattern::PatternEncoder;
use log4rs::Config;
use std::fs;
use string_builder::Builder;

/*
 * This struct is used to provide logging functionality
 */
const LOGTEMPLATE: &str = "log4rs.tmp";
/*
 * This constant is used to provide the log pattern
 */
const LOGPATTERN: &str =
    "{d(%Y-%m-%d %H:%M:%S.%f %z)} | Pid/Tid: {({P}):5.5}/{({I}):5.5} | {h({({l}):5.5})} | {m}{n}";

/*
 * This struct is used to provide logging functionality
 */
pub struct Log {}

impl Log {
    /*
     * This function is used to register the logger
     */
    pub fn RegisterLogger(args: &Vec<String>) -> bool {
        let mut commandline = CommandLine::new();

        let mut builder = Builder::default();
        builder.append(format!(
            "{}={};",
            LogConstants::PARAM_SERVER_LOGCONFIG,
            LogConstants::VALUE_DEF_SERVER_LOGCFGFILE
        ));
        builder.append(format!(
            "{}={};",
            LogConstants::PARAM_SERVER_LOGOUTPUTPATH,
            LogConstants::VALUE_DEF_SERVER_LOGOUTPUTPATH
        ));
        builder.append(format!(
            "{}={};",
            LogConstants::PARAM_SERVER_LOGFILENAME,
            LogConstants::VALUE_DEF_LOGFILENAME
        ));
        builder.append(format!(
            "{}={}",
            LogConstants::PARAM_LOGLEVEL,
            LogConstants::VALUE_DEF_LOGLEVEL
        ));
        commandline.ParseArgs(args.to_vec(), builder.string().unwrap());

        let loglevel = Functions::to_static_str(
            commandline.ArgAsString(String::from(LogConstants::PARAM_LOGLEVEL)),
        );
        let logconfig = Functions::to_static_str(
            commandline.ArgAsString(String::from(LogConstants::PARAM_SERVER_LOGCONFIG)),
        );
        let logoutput = Functions::to_static_str(
            commandline.ArgAsString(String::from(LogConstants::PARAM_SERVER_LOGOUTPUTPATH)),
        );
        let logfilename = Functions::to_static_str(
            commandline.ArgAsString(String::from(LogConstants::PARAM_SERVER_LOGFILENAME)),
        );

        let resourcefile = crate::Templates::LogConfigAsset::get(LOGTEMPLATE).unwrap();
        let log4template = std::str::from_utf8(&resourcefile.data).unwrap().to_string();

        let mut log4rsStr = log4template.replace("%PATH%", logoutput);
        log4rsStr = log4rsStr.replace("%LOGNAME%", logfilename);
        log4rsStr = log4rsStr.replace("%LOGLEVEL%", loglevel);

        let mut result = !log4rsStr.is_empty();
        result = result && Functions::writefilefromstring(logconfig, &log4rsStr).is_ok();
        result = result && log4rs::init_file(logconfig, Default::default()).is_ok();
        result = result && fs::remove_file(logconfig).is_ok();

        if !result {
            result = Log::CreateDefaultConfig(loglevel, logoutput, logfilename);
        }

        result
    }

    /*
     * This function is used to dump the log
     */
    pub fn Dump(fmt: &'static str, target: &'static str, level: LevelFilter, args: &[&str]) {
        let msg = fmt.format(args);

        match level {
            LevelFilter::Info => {
                info!(target: target, "{}", msg)
            }
            LevelFilter::Warn => {
                warn!(target: target, "{}", msg)
            }
            LevelFilter::Error => {
                error!(target: target, "{}", msg)
            }
            LevelFilter::Trace => {
                trace!(target: target, "{}", msg)
            }
            LevelFilter::Debug => {
                debug!(target: target, "{}", msg)
            }
            LevelFilter::Off => Log::Print(fmt, level, args),
        }
    }

    /*
     * This function is used to print the log
     */
    pub fn Print(fmt: &'static str, level: LevelFilter, args: &[&str]) {
        Self::Dump(fmt, "stdout", level, args);
    }

    /*
     * This function is used to get the log level
     */
    pub fn GetLevel(level: &str) -> Option<LevelFilter> {
        match level {
            "off" => Some(LevelFilter::Off),
            "info" => Some(LevelFilter::Info),
            "warn" => Some(LevelFilter::Warn),
            "error" => Some(LevelFilter::Error),
            "trace" => Some(LevelFilter::Trace),
            "debug" => Some(LevelFilter::Debug),
            _ => None,
        }
    }

    /*
     * This function is used to create the default configuration
     */
    fn CreateDefaultConfig(
        loglevel: &'static str,
        logoutput: &'static str,
        logfilename: &'static str,
    ) -> bool {
        let mut result = false;

        let trigger_size = Byte::parse_str("30.00 MB", true).unwrap().as_u64();
        let trigger = Box::new(SizeTrigger::new(trigger_size));

        let roller_count = 10;
        let roller_base = 1;

        let roller_pattern =
            Functions::to_static_str(format!("{}/{}_{{}}.gz", logoutput, logfilename));

        let roller = Box::new(
            FixedWindowRoller::builder()
                .base(roller_base)
                .build(roller_pattern, roller_count)
                .unwrap(),
        );

        let compound_policy = Box::new(CompoundPolicy::new(trigger.clone(), roller.clone()));

        let logappender = RollingFileAppender::builder()
            .encoder(Box::new(PatternEncoder::new(LOGPATTERN)))
            .build(
                format!("{}/{}.log", logoutput, logfilename),
                compound_policy,
            )
            .unwrap();

        let stdout = ConsoleAppender::builder()
            .encoder(Box::new(PatternEncoder::new(LOGPATTERN)))
            .build();

        let levelOption = Log::GetLevel(loglevel);
        if let Some(level) = levelOption {
            let config = Config::builder()
                .appender(Appender::builder().build("stdout", Box::new(stdout)))
                .appender(Appender::builder().build("Appender_log", Box::new(logappender)))
                .logger(
                    Logger::builder()
                        .appender("Appender_log")
                        .build(LogConstants::LOGGERDEF, level),
                )
                .build(Root::builder().appender("stdout").build(level))
                .unwrap();

            result = log4rs::init_config(config).is_ok();
        }

        result
    }
}
