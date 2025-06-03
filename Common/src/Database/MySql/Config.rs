//! Using the design pattern builder to create a struct Config by a ConfigBuilder for the configuration.
//! Because the configuration doesn't change for this code, a public singelton is created to access easily the configuration.

#![allow(non_snake_case)]

/// Imports the `Deserialize` and `Serialize` traits from the `serde_derive` crate,
/// enabling serialization and deserialization of data structures for this module.
use serde_derive::{Deserialize, Serialize};
use serde_json::Error;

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
    pub limitation: u16,
    pub max_connection_trials: u16,
    pub max_poolsize: usize,
}

impl Config {
    /// Function that implement struct Config and build a default value from type ConfigBuilder
    ///
    /// # Return
    ///
    /// * `ConfigBuilder`
    pub fn builder() -> ConfigBuilder {
        ConfigBuilder::new()
    }

    /// Function that get
    ///
    /// # Return
    ///
    /// * `ConfigBuilder`
    pub fn to_json(&self) -> Result<String, Error> {
        let result = serde_json::to_string(self);
        result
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
    pub limitation: u16,
    pub max_connection_trials: u16,
    pub max_poolsize: usize,
}

impl ConfigBuilder {
    /// Function to create a new object of struct ConfigBuilder
    ///
    /// # Return
    ///
    /// * `ConfigBuilder` - with the arguments from the configuration
    pub fn new() -> Self {
        let mut this = Self::default();
        this.limitation = 10;
        this.max_connection_trials = 3;
        this.max_poolsize = 3;
        this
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
    pub fn read_config(mut self, contents: &str) -> Result<ConfigBuilder, String> {
        let result = serde_json::from_str::<Config>(contents);
        if let Ok(cfgdata) = result {
            self.database = cfgdata.database;
            self.ssl = cfgdata.ssl;
            self.user = cfgdata.user;
            self.password = cfgdata.password;
            self.dbserver = cfgdata.dbserver;
            self.port = cfgdata.port;
            self.database_name = cfgdata.database_name;
            self.placeholderinifile = cfgdata.placeholderinifile;
            self.limitation = cfgdata.limitation;
            self.max_connection_trials = cfgdata.max_connection_trials;
            self.max_poolsize = cfgdata.max_poolsize;
            Ok(self)
        } else {
            Err(result.err().unwrap().to_string())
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
            limitation: self.limitation,
            max_connection_trials: self.max_connection_trials,
            max_poolsize: self.max_poolsize,
        }
    }
}
