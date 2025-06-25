//! This module provides configuration structures and builder patterns for MySQL database connections.
//!
//! # Overview
//!
//! The `MySqlConfig` module defines a `Config` struct to represent MySQL connection settings,
//! and a `ConfigBuilder` struct to facilitate constructing and loading configuration data,
//! typically from a JSON file.
//!
//! # Structs
//!
//! - [`Config`]: Holds all configuration parameters required for connecting to a MySQL database.
//! - [`ConfigBuilder`]: Implements the builder pattern for constructing a `Config` instance,
//!   including reading from a configuration file.
//!
//! # Usage
//!
//! Use `ConfigBuilder::new()` to create a builder, optionally load configuration from a JSON string
//! with `read_config`, and finally call `build` to obtain a `Config` instance.
//!
//! # Example
//!
//! ```rust
//! use crate::Database::MySql::Config::MySqlConfig::{Config, ConfigBuilder};
//!
//! let config_json = r#"{
//!     "database": "mydb",
//!     "ssl": "required",
//!     "user": "admin",
//!     "password": "secret",
//!     "dbserver": "localhost",
//!     "port": "3306",
//!     "database_name": "mydb",
//!     "connection_string": null,
//!     "placeholderinifile": "config.ini",
//!     "limitation": 10,
//!     "max_connection_trials": 3,
//!     "max_poolsize": 3
//! }"#;
//!
//! let builder = ConfigBuilder::new()
//!     .read_config(config_json)
//!     .expect("Failed to read config");
//! let config = builder.build(Some("/app"));
//! ```
//!
//! # Features
//!
//! - Serialization and deserialization via `serde`.
//! - Builder pattern for flexible configuration construction.
//! - Optional JSON configuration loading.
//! - Default values for certain fields.
//!
//! # Errors
//!
//! - `read_config` returns an error if the JSON is invalid or missing required fields.
//! - `to_json` returns a `serde_json::Error` if serialization fails.
#![allow(non_snake_case)]
pub mod MySqlConfig {
    use serde_derive::{Deserialize, Serialize};
    use serde_json::Error;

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
        pub connection_string: Option<String>,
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
        pub connection_string: Option<String>,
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
                self.connection_string = cfgdata.connection_string;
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
                connection_string: self.connection_string,
                placeholderinifile,
                limitation: self.limitation,
                max_connection_trials: self.max_connection_trials,
                max_poolsize: self.max_poolsize,
            }
        }
    }
}
