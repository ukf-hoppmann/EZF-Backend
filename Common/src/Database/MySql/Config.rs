//! This module provides configuration structures and builder patterns for MySQL database connections.
//!
//! # Overview
//!
//! The `MySqlConfig` module defines the `Config` struct, which holds all necessary parameters for connecting to a MySQL database,
//! and a `ConfigBuilder` struct, which implements the builder pattern for constructing `Config` instances, including reading from
//! JSON configuration files.
//!
//! # Structures
//!
//! - [`Config`]: Represents the MySQL configuration, including database credentials, server information, and connection options.
//! - [`ConfigBuilder`]: A builder for `Config`, supporting default values and reading configuration from a JSON string.
//!
//! # Usage
//!
//! Typical usage involves creating a `ConfigBuilder` using [`Config::builder()`], optionally reading configuration from a file,
//! and then building a `Config` instance.
//!
//! ```rust
//! use crate::Database::MySql::Config::MySqlConfig::Config;
//!
//! let builder = Config::builder();
//! let builder = builder.read_config(json_str)?;
//! let config = builder.build(Some("/app/dir"));
//! ```
//!
//! # Features
//!
//! - Serialization and deserialization via `serde`.
//! - Default values for certain configuration fields.
//! - Builder pattern for flexible and safe configuration construction.
//! - Optional support for application directory prefixing in file paths.
//!
//! # Errors
//!
//! - Reading configuration from a JSON string may fail if the input is invalid JSON or missing required fields.
//!
//! # See Also
//!
//! - [`serde_json`]: Used for serialization and deserialization of configuration data.
//! - [`serde_derive`]: Used for deriving serialization traits.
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
            match serde_json::from_str::<Config>(contents) {
                Ok(cfgdata) => {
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
                }
                Err(error) => Err(error.to_string()),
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
