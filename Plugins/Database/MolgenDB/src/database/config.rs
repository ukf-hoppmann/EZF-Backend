//! MolgenDB-local MSSQL configuration.

use serde::{ Deserialize, Serialize };

#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub tls: u8,
    pub auth_type: String,
    pub user: String,
    pub password: String,
    pub dbserver: String,
    pub port: String,
    pub database_name: String,
    pub connection_string: Option<String>,
    pub placeholderinifile: String,
    pub limitation: u16,
    pub max_connection_trials: u16,
    pub max_poolsize: usize,
}

impl Config {
    pub fn builder() -> ConfigBuilder {
        ConfigBuilder::new()
    }
}

#[derive(Default)]
pub struct ConfigBuilder {
    tls: u8,
    auth_type: String,
    user: String,
    password: String,
    dbserver: String,
    port: String,
    database_name: String,
    connection_string: Option<String>,
    placeholderinifile: String,
    limitation: u16,
    max_connection_trials: u16,
    max_poolsize: usize,
}

impl ConfigBuilder {
    pub fn new() -> Self {
        let mut this = Self::default();
        this.tls = tiberius::EncryptionLevel::NotSupported as u8;
        this.limitation = 10;
        this.max_connection_trials = 3;
        this.max_poolsize = 3;
        this
    }

    pub fn read_config(mut self, contents: &str) -> Result<Self, String> {
        let cfgdata = serde_json::from_str::<Config>(contents).map_err(|error| error.to_string())?;

        self.tls = cfgdata.tls;
        self.auth_type = cfgdata.auth_type;
        self.user = cfgdata.user;
        self.password = cfgdata.password;
        self.dbserver = cfgdata.dbserver;
        self.port = cfgdata.port;
        self.database_name = cfgdata.database_name;
        self.connection_string = cfgdata.connection_string;
        self.placeholderinifile = cfgdata.placeholderinifile;
        self.limitation = cfgdata.limitation;
        self.max_connection_trials = cfgdata.max_connection_trials;
        self.max_poolsize = cfgdata.max_poolsize;
        Ok(self)
    }

    pub fn build(self, appdir: Option<&str>) -> Config {
        let placeholderinifile = match appdir {
            Some(app) => format!("{app}/{}", self.placeholderinifile),
            None => self.placeholderinifile,
        };

        Config {
            tls: self.tls,
            auth_type: self.auth_type,
            user: self.user,
            password: self.password,
            dbserver: self.dbserver,
            port: self.port,
            database_name: self.database_name,
            connection_string: self.connection_string,
            placeholderinifile,
            limitation: self.limitation,
            max_connection_trials: self.max_connection_trials,
            max_poolsize: self.max_poolsize,
        }
    }
}

/// Resolves a single `{TOKEN}` placeholder from the plugin-local INI file.
///
/// The database plugin owns this configuration convention; it must not depend on
/// host-wide helper code for credential/server substitution.
pub(crate) fn resolve_placeholder(
    ini_path: &std::path::Path,
    token: &str,
    configured_value: &str
) -> Result<String, String> {
    let content = std::fs
        ::read_to_string(ini_path)
        .map_err(|error|
            format!("failed to read placeholder file '{}': {error}", ini_path.display())
        )?;

    let value = content
        .lines()
        .map(str::trim_end)
        .filter_map(|line| line.split_once('|'))
        .find_map(|(key, value)| (key == token).then_some(value))
        .ok_or_else(|| format!("placeholder '{token}' is not configured"))?;

    Ok(configured_value.replace(&format!("{{{token}}}"), value))
}
