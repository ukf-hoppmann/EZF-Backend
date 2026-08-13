//! Module for handling Microsoft SQL Server configuration.
//!
//! This module provides the `Config` struct for representing configuration options,
//! and a `ConfigBuilder` for constructing `Config` instances, including reading from JSON.
//!
//! # Structs
//!
//! - [`Config`]: Holds all configuration parameters for connecting to a Microsoft SQL Server database.
//! - [`ConfigBuilder`]: Builder pattern for constructing `Config` instances, with support for reading from JSON.
//!
//! # Example
//!
//!
//! use crate::Config::MsSqlConfig;
//!
//! let config_json = r#"{
//!     "tls": 0,
//!     "auth_type": auto,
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
//! let builder = Config::builder()
//!     .read_config(config_json)
//!     .expect("Failed to read config");
//! let config = builder.build(Some("/app"));
//!
//!
//! # Features
//!
//! - Serialization and deserialization via `serde`.
//! - Builder pattern for flexible configuration creation.
//! - Default values for several fields.
//! - Optional support for custom application directory for the placeholder ini file.
//!
//! # Errors
//!
//! - Reading configuration from JSON may fail if the input is invalid, returning a descriptive error string.
#![allow(non_snake_case)]

pub mod MsSqlConfig {
    use serde_derive::{ Deserialize, Serialize };
    use serde_json::Error;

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

        pub fn to_json(&self) -> Result<String, Error> {
            let result = serde_json::to_string(self);
            result
        }
    }

    #[derive(Default)]
    pub struct ConfigBuilder {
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

    impl ConfigBuilder {
        pub fn new() -> Self {
            let mut this = Self::default();
            this.tls = tiberius::EncryptionLevel::NotSupported as u8;
            this.limitation = 10;
            this.max_connection_trials = 3;
            this.max_poolsize = 3;
            this
        }

        pub fn read_config(mut self, contents: &str) -> Result<ConfigBuilder, String> {
            match serde_json::from_str::<Config>(contents) {
                Ok(cfgdata) => {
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
                Err(error) => Err(error.to_string()),
            }
        }

        pub fn build(self, appdir: Option<&str>) -> Config {
            let mut placeholderinifile = self.placeholderinifile;

            if let Some(app) = appdir {
                placeholderinifile = format!("{}/{}", app, placeholderinifile);
            }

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
}
