//! This module provides functionality for establishing a connection to a Microsoft SQL Server database
//! using configuration parameters and helper functions for placeholder substitution.
//!
//! # Modules
//!
//! - `MsSqlConnection`: Contains the `DbConnection` struct and its implementation for connecting to MSSQL.
//!
//! # Structs
//!
//! - `DbConnection`: Represents a database connection state and provides an async method to establish a connection.
//!
//! # Functions
//!
//! - `establish_connection`: Reads configuration, substitutes placeholders, and establishes a connection to the MSSQL database.
//!
//! # Safety
//!
//! - `DbConnection` is marked as `Send` and `Sync` via unsafe implementations to allow usage across threads.
//!
//! # Dependencies
//!
//! - Uses `tiberius` for SQL Server connection configuration.
//! - Uses `welds_connections` for MSSQL client pooling.
//! - Uses `dotenvy` for environment variable loading.
//! - Uses helper functions for placeholder substitution in configuration values.
//!
//! # Errors
//!
//! - Returns an error if the connection to the database cannot be established.
#![allow(non_snake_case)]

#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlConnection {
    extern crate odbc;
    use crate::Database::{
        MsSql::Config::MsSqlConfig::Config, DATABASENAME, DBSERVER, PASSWORD, USERNAME,
    };
    use std::path::PathBuf;
    use tiberius::AuthMethod;
    use welds_connections::mssql::MssqlClient;

    /// Struct for the database connection
    #[derive(Default)]
    pub(crate) struct DbConnection {
        pub(crate) connected: bool,
    }

    /*
     * This implementation is used to implement the Send and Sync traits
     */
    unsafe impl Send for DbConnection {}
    unsafe impl Sync for DbConnection {}

    impl DbConnection {
        /// Function that implement struct DbConnection to read the URL from the configuration adn establish the connection
        /// by calling the function establish from the singelton ConnectionFactory
        ///
        /// # Argument
        ///
        /// * `DbConnection`
        ///
        /// # Return
        ///
        /// * `Ok(con)` - as a `MysqlConnection`
        /// * `Err("Could not connect to database")` - if the connection to the database failed
        pub(crate) async fn establish_connection(
            &self,
            config: &Config,
        ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
            dotenvy::dotenv().ok();

            let db_port = &config.port;
            let poolsize = config.max_poolsize;

            let encryptionlevel;
            match config.tls {
                0 => encryptionlevel = tiberius::EncryptionLevel::Off,
                1 => encryptionlevel = tiberius::EncryptionLevel::On,
                2 => encryptionlevel = tiberius::EncryptionLevel::NotSupported,
                3 => encryptionlevel = tiberius::EncryptionLevel::Required,
                _ => encryptionlevel = tiberius::EncryptionLevel::NotSupported,
            }

            let mut db_user = "";
            let ref userResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                USERNAME,
                &config.user,
            );

            if let Ok(user) = userResult {
                db_user = user;
            }

            let mut db_password = "";
            let ref pwdResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                PASSWORD,
                &config.password,
            );

            if let Ok(pwd) = pwdResult {
                db_password = pwd;
            }

            let mut db_server = "";
            let ref serverResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                DBSERVER,
                &config.dbserver,
            );

            if let Ok(server) = serverResult {
                db_server = server;
            }

            let mut db_database_name = "";
            let ref databaseNameResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                DATABASENAME,
                &config.database_name,
            );
            if let Ok(databaseName) = databaseNameResult {
                db_database_name = databaseName;
            }

            // Using the builder method to construct the options.
            let mut config = tiberius::Config::new();

            config.host(db_server);
            config.port(db_port.parse::<u16>().unwrap());
            config.database(db_database_name);

            // // Using SQL Server authentication.
            config.authentication(AuthMethod::sql_server(db_user.to_uppercase(), db_password));
            config.encryption(encryptionlevel);

            // // on production, it is not a good idea to do this
            config.trust_cert();
            config.instance_name(db_database_name);

            let result = welds::connections::mssql::MssqlClient::new(config, poolsize);
            result
        }
    }
}
