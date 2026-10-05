pub mod Logger;

/*
 * This module contains the log constants
 */
pub mod LogConstants {
    /*
     * Log4rs configuration file
     */
    pub static PARAM_SERVER_LOGCONFIG: &'static str = "-Detl.logconfigfile";
    /*
     * Log4rs output path
     */
    pub static PARAM_SERVER_LOGOUTPUTPATH: &'static str = "-Detl.logoutputpath";
    /*
     * Log4rs log file name
     */
    pub static PARAM_SERVER_LOGFILENAME: &'static str = "-Detl.logfilename";
    /*
     * Log4rs log level
     */
    pub static PARAM_LOGLEVEL: &'static str = "-Detl.loglevel";
    /*
     * Log4rs log sink
     */
    pub static PARAM_SERVER_LOGSINK: &'static str = "-Detl.logsink";
    /*
     * Default log configuration file
     */
    pub static VALUE_DEF_SERVER_LOGCFGFILE: &'static str = "log4rs.yml";
    /*
     * Default log output path
     */
    pub static VALUE_DEF_SERVER_LOGOUTPUTPATH: &'static str = "/tmp";
    /*
     * Default log level
     */
    pub static VALUE_DEF_LOGLEVEL: &'static str = "info";
    /*
     * Default log file name
     */
    pub static VALUE_DEF_LOGFILENAME: &'static str = "backend";

    /*
     * Ui logger definition
     */
    pub const USERINTERFACELOGGERDEF: &'static str = "userinterface";

    /*
     * Default logger definition
     */
    #[cfg(target_os = "linux")]
    pub const LOGGERDEF: &'static str = "unix";
    /*
     * Default logger definition
     */
    #[cfg(target_os = "macos")]
    pub const LOGGERDEF: &'static str = "macos";
    /*
     * Default logger definition
     */
    #[cfg(target_os = "windows")]
    pub const LOGGERDEF: &'static str = "windows";

    /*
     * This enumeration is used to define the log levels
     */
    #[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum LogLevel {
        OFF = 0x00,
        INFO = 0x01,
        WARN = 0x02,
        ERROR = 0x04,
        FATAL = 0x08,
        DEBUG = 0x10,
    }
}

pub(crate) mod Templates {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "templates/log/config/"]
    pub struct LogConfigAsset;
}
