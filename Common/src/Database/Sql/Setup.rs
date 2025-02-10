//! Using the design pattern builder to create a struct Config by a ConfigBuilder for the configuration.
//! Because the configuration doesn't change for this code, a public singelton is created to access easily the configuration.

#![allow(non_snake_case)]

use serde_derive::{Deserialize, Serialize};

pub(crate) const USERNAME: &'static str = "USERNAME";
pub(crate) const PASSWORD: &'static str = "PASSWORD";
pub(crate) const DBSERVER: &'static str = "DBSERVER";
pub(crate) const DATABASENAME: &'static str = "DATABASENAME";

/// Struct to save the data from the configuration file
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub database: String,
    pub ssl: String,
    pub user: String,
    pub password: String,
    pub dbserver: String,
    pub port: String,
    pub database_name: String,
    pub placeholderinifile: String,
    pub max_connection_trials: u16,
}

impl Config {
    /// Function that implement struct Config and build a fefault value from type ConfigBuilder
    ///
    /// # Return
    ///
    /// * `ConfigBuilder`
    pub fn builder() -> ConfigBuilder {
        ConfigBuilder::new()
    }
}

/// Struct as design pattern Builder for the configuration
#[derive(Default)]
pub struct ConfigBuilder {
    pub database: String,
    pub ssl: String,
    pub user: String,
    pub password: String,
    pub dbserver: String,
    pub port: String,
    pub database_name: String,
    pub placeholderinifile: String,
    pub max_connection_trials: u16,
}

impl ConfigBuilder {
    /// Function to create a new object of struct ConfigBuilder
    ///
    /// # Return
    ///
    /// * `ConfigBuilder` - with the arguments from the configuration
    pub fn new() -> Self {
        Self {
            database: String::default(),
            ssl: String::default(),
            user: String::default(),
            password: String::default(),
            dbserver: String::default(),
            port: String::default(),
            database_name: String::default(),
            placeholderinifile: String::default(),
            max_connection_trials: 3,
        }
    }
    /// Function that implement struct ConfigBuilder and read the configuration-file and write it into struct Config
    ///
    /// # Arguments
    ///
    /// *`ConfigBuilder` - as self
    /// *`contents` - as `String` that is the content of the configuration-file
    ///
    /// # Return
    ///
    /// * `Ok(self)` - as ConfigBuilder
    /// * `Err("Could not read configuration-file")` - if reading the file failed
    pub fn read_config(mut self, contents: String) -> Result<ConfigBuilder, String> {
        let cfg: Result<Config, serde_json::Error> = serde_json::from_str(&contents);
        if cfg.is_ok() {
            let cfgdata = cfg.unwrap();
            self.database = cfgdata.database;
            self.ssl = cfgdata.ssl;
            self.user = cfgdata.user;
            self.password = cfgdata.password;
            self.dbserver = cfgdata.dbserver;
            self.port = cfgdata.port;
            self.database_name = cfgdata.database_name;
            self.placeholderinifile = cfgdata.placeholderinifile;
            self.max_connection_trials = cfgdata.max_connection_trials;

            Ok(self)
        } else {
            Err("Could not read configuration-file".to_string())
        }
    }

    /// Function that implement struct ConfigBuilder but build now struct Config
    ///
    /// # Argument
    ///
    /// * `Config` - as self
    ///
    /// # Return
    ///
    /// * `Config` - with the arguments of the configuration file
    pub fn build(self, appdir: Option<&str>) -> Config {
        let mut placeholderinifile = self.placeholderinifile;

        if let Some(app) = appdir {
            placeholderinifile = format!("{}/{}", app, placeholderinifile)
        }

        Config {
            database: self.database,
            ssl: self.ssl,
            user: self.user,
            password: self.password,
            dbserver: self.dbserver,
            port: self.port,
            database_name: self.database_name,
            placeholderinifile,
            max_connection_trials: self.max_connection_trials,
        }
    }
}
