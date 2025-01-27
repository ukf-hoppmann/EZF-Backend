pub mod Logger;

pub mod LogConstants {

    /// <summary>
    /// The parameter server config file.
    /// </summary>
    pub static PARAM_SERVER_LOGCONFIG: &'static str = "-Detl.logconfigfile";
    /// <summary>
    /// The parameter server output path.
    /// </summary>
    pub static PARAM_SERVER_LOGOUTPUTPATH: &'static str = "-Detl.logoutputpath";
    /// <summary>
    /// The parameter server log file name.
    /// </summary>
    pub static PARAM_SERVER_LOGFILENAME: &'static str = "-Detl.logfilename";
    /// <summary>
    /// The parameter loglevel.
    /// </summary>
    pub static PARAM_LOGLEVEL: &'static str = "-Detl.loglevel";
    /// <summary>
    /// The parameter server logsink.
    /// </summary>
    pub static PARAM_SERVER_LOGSINK: &'static str = "-Detl.logsink";
    /// <summary>
    /// The value client def cfgfile.
    /// </summary>
    pub static VALUE_DEF_SERVER_LOGCFGFILE: &'static str = "log4rs.yml";
    /// <summary>
    /// The value default log output
    /// </summary>
    pub static VALUE_DEF_SERVER_LOGOUTPUTPATH: &'static str = "/tmp";
    /// <summary>
    /// The value def loglevel.
    /// </summary>
    pub static VALUE_DEF_LOGLEVEL: &'static str = "All";
    /// <summary>
    /// The default log file name
    /// </summary>
    pub static VALUE_DEF_LOGFILENAME: &'static str = "etlservice";
    #[cfg(target_os = "linux")]
    pub const LOGGERDEF: &'static str = "unix";
    #[cfg(target_os = "macos")]
    pub const LOGGERDEF: &'static str = "macos";
    #[cfg(target_os = "windows")]
    pub const LOGGERDEF: &'static str = "windows";

    /// <summary>
    /// Log level.
    /// </summary>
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
