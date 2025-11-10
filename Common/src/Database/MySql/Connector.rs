//! This module provides functionality for establishing a MySQL database connection using configuration values,
//! including support for placeholder substitution from an ini file. It defines the `DbConnection` struct and
//! its associated methods for connecting to a MySQL database using the `welds_connections` and `sqlx` crates.
//!
//! # Features
//! - Reads database connection parameters (user, password, server, database name, etc.) from a configuration struct.
//! - Supports placeholder substitution for sensitive values using a helper function and an ini file.
//! - Constructs a MySQL connection URL dynamically.
//! - Establishes a connection using `welds::connections::mysql::connect`.
//! - Configures connection pool options, including logging of slow statements.
//!
//! # Structs
//! - `DbConnection`: Represents the state of the database connection.
//!
//! # Methods
//! - `establish_connection`: Asynchronously establishes a connection to the MySQL database using the provided configuration.
//!
//! # Errors
//! Returns `Error::PoolError` if the connection to the database could not be established.
//!
//! # Example
//! ```rust,ignore
//! let config = ...; // Load your MySqlConfig::Config
//! let db_conn = DbConnection::default();
//! let client = db_conn.establish_connection(&config).await?;
//! ```
#![allow(non_snake_case)]
#[cfg(feature = "db_mysql")]
pub(crate) mod MySqlConnection {
    use crate::Database::{
        MySql::Config::MySqlConfig::Config, DATABASENAME, DBSERVER, PASSWORD, USERNAME,
    };
    use log::LevelFilter;
    use sqlx::ConnectOptions;
    use std::{path::PathBuf, time::Duration};
    use welds_connections::{mysql::MysqlClient, Error};

    /// Struct for the database connection
    #[derive(Default)]
    pub(crate) struct DbConnection {
        pub(crate) connected: bool,
    }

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
        ) -> anyhow::Result<MysqlClient, Error> {
            dotenvy::dotenv().ok();

            let ssl_mode = &config.ssl;
            let db_port = &config.port;
            let db_database = &config.database;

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

            let db_url = format!(
                "{}://{}:{}@{}:{}/{}{}",
                db_database, db_user, db_password, db_server, db_port, db_database_name, ssl_mode
            );

            let clientResult = welds::connections::mysql::connect(&db_url).await;
            if let Ok(client) = clientResult {
                let pool = client.as_sqlx_pool();
                let connectorOptionsRef = pool.connect_options();
                let connectorOptions = connectorOptionsRef.as_ref()
                    as *const sqlx::mysql::MySqlConnectOptions
                    as *mut sqlx::mysql::MySqlConnectOptions;
                if let Some(options) = unsafe { connectorOptions.as_mut() } {
                    let opts = options
                        .clone()
                        .log_slow_statements(LevelFilter::Warn, Duration::from_secs(5));
                    pool.set_connect_options(opts);
                    return Ok(pool.clone().into());
                }
            }

            Err(Error::PoolError)
        }
    }
}
