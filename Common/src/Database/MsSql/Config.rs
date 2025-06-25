//! This module provides configuration structures and builder patterns for connecting to a Microsoft SQL Server database.
//!
//! # Overview
//!
//! The `MsSqlConfig` module defines the following key components:
//!
//! - `Config`: A struct representing the configuration required to connect to an MS SQL database, including fields such as TLS level, user credentials, server address, port, database name, connection string, and various connection limits.
//! - `ConfigBuilder`: A builder struct for incrementally constructing a `Config` instance, supporting default values and reading configuration from a JSON file.
//!
//! # Usage
//!
//! 1. Use `Config::builder()` to create a new `ConfigBuilder` instance with default values.
//! 2. Optionally, call `read_config` on the builder to populate fields from a JSON configuration string.
//! 3. Call `build` to create a finalized `Config` instance, optionally specifying an application directory for the placeholder INI file path.
//! 4. Use `to_json` on a `Config` instance to serialize it back to a JSON string.
//!
//! # Example
//!
//! ```rust
//! use crate::Database::MsSql::Config::MsSqlConfig::Config;
//!
//! let config_json = r#"{
//!     "tls": 0,
//!     "user": "sa",
//!     "password": "password",
//!     "dbserver": "localhost",
//!     "port": "1433",
//!     "database_name": "testdb",
//!     "connection_string": null,
//!     "placeholderinifile": "config.ini",
//!     "limitation": 10,
//!     "max_connection_trials": 3,
//!     "max_poolsize": 3
//! }"#;
//!
//! let builder = Config::builder()
//!     .read_config(config_json)
//!     .expect("Failed to read config");
//! let config = builder.build(Some("/app"));
//! let json = config.to_json().unwrap();
//! ```
//!
//! # Dependencies
//!
//! - `serde` and `serde_derive` for serialization and deserialization.
//! - `serde_json` for JSON parsing.
//! - `tiberius` for MS SQL encryption level constants.
//!
//! # Notes
//!
//! - The builder pattern allows for flexible and safe construction of configuration objects.
//! - Default values are provided for several fields to simplify configuration management.
//! - Error handling is performed when reading configuration from JSON.
#![allow(non_snake_case)]

pub mod MsSqlConfig {
    use serde_derive::{Deserialize, Serialize};
    use serde_json::Error;

    /// Struct to save the data from the configuration file
    #[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
    pub struct Config {
        pub tls: u8,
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
        pub tls: u8,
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
            this.tls = tiberius::EncryptionLevel::NotSupported as u8;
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
                self.tls = cfgdata.tls;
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
                tls: self.tls,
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
