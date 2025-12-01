//! This module provides configuration structures and builder patterns for connecting to a Microsoft SQL Server database.
//!
//! # Overview
//!
//! The `MsSqlConfig` module defines the `Config` struct, which holds all necessary configuration parameters for establishing a connection to an MSSQL database. It also provides a `ConfigBuilder` struct that implements the builder pattern, allowing for flexible and safe construction of configuration objects, including reading from a JSON configuration file.
//!
//! # Features
//!
//! - Serialization and deserialization of configuration via `serde`.
//! - Builder pattern for constructing configuration objects.
//! - Default values for several configuration fields.
//! - Utility methods for reading configuration from a JSON string and converting configuration to JSON.
//!
//! # Example
//!
//! ```rust
//! use crate::Database::MsSql::Config::MsSqlConfig::Config;
//!
//! let config_json = r#"{
//!     "tls": 0,
//!     "user": "username",
//!     "password": "password",
//!     "dbserver": "localhost",
//!     "port": "1433",
//!     "database_name": "mydb",
//!     "connection_string": null,
//!     "placeholderinifile": "config.ini",
//!     "limitation": 10,
//!     "max_connection_trials": 3,
//!     "max_poolsize": 3
//! }"#;
//!
//! let builder = Config::builder().read_config(config_json).unwrap();
//! let config = builder.build(Some("/app/dir"));
//! ```
//!
//! # Structs
//!
//! - [`Config`]: Holds the configuration parameters for the MSSQL connection.
//! - [`ConfigBuilder`]: Builder for constructing `Config` instances, including reading from JSON.
//!
//! # Methods
//!
//! - `Config::builder()`: Returns a new `ConfigBuilder` with default values.
//! - `Config::to_json()`: Serializes the configuration to a JSON string.
//! - `ConfigBuilder::new()`: Creates a new builder with default values.
//! - `ConfigBuilder::read_config()`: Reads configuration from a JSON string.
//! - `ConfigBuilder::build()`: Builds a `Config` instance, optionally prepending an application directory to the placeholder ini file path.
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
