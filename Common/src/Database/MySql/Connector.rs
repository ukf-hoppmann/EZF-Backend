//! This module provides functionality for establishing a MySQL database connection using configuration values,
//! including support for placeholder substitution from an ini file. It defines the `DbConnection` struct,
//! which manages the connection state, and implements an asynchronous method to establish a connection
//! using the provided configuration. The connection options are further customized to log slow statements.
//!
//! # Modules
//!
//! - `MySqlConnection`: Contains the `DbConnection` struct and its associated methods for managing MySQL connections.
//!
//! # Structs
//!
//! - `DbConnection`: Represents the state of the database connection.
//!
//! # Functions
//!
//! - `establish_connection`: Asynchronously establishes a MySQL connection using configuration values, with support
//!   for placeholder substitution and custom connection options. Returns a `MysqlClient` on success or an error if
//!   the connection fails.
//!
//! # Dependencies
//!
//! - `dotenvy` for loading environment variables.
//! - `welds_connections` and `welds` for MySQL connection management.
//! - `sqlx` for connection options customization.
//! - `log` for logging slow SQL statements.
//!
//! # Errors
//!
//! Returns `Error::PoolError` if the connection to the database cannot be established.
#![allow(non_snake_case)]

#[cfg(feature = "db_mysql")]
pub(crate) mod MySqlConnection {
    use log::LevelFilter;
    use sqlx::ConnectOptions;
    use std::{path::PathBuf, time::Duration};
    use welds_connections::{mysql::MysqlClient, Error};

    use crate::Database::{
        MySql::Config::MySqlConfig::Config, DATABASENAME, DBSERVER, PASSWORD, USERNAME,
    };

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
