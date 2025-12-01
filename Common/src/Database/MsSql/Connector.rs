//! This module provides functionality for establishing a connection to a Microsoft SQL Server database
//! using configuration parameters and environment variables. It defines the `DbConnection` struct,
//! which manages the connection state and provides an asynchronous method to establish a connection
//! using the provided configuration. The connection setup supports placeholder substitution for sensitive
//! information (such as username and password) and allows for various encryption levels. The connection
//! is established using the `tiberius` and `welds_connections` crates, with support for connection pooling.
//!
//! # Features
//! - Reads database connection parameters from configuration and environment variables
//! - Supports placeholder substitution for credentials and server information
//! - Configurable encryption levels for secure connections
//! - Connection pooling support
//! - Implements `Send` and `Sync` for safe concurrent usage
//!
//! # Usage
//! Use the `DbConnection::establish_connection` async method to create a new connection to the database.
//! The method returns a `Result` containing a `MssqlClient` on success or an error if the connection fails.
//!
//! # Example
//! ```rust,ignore
//! let db_connection = DbConnection::default();
//! let client = db_connection.establish_connection(&config).await?;
//! ```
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
