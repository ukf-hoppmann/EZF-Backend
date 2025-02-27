#![allow(non_snake_case)]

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
    pub(crate) async fn establish_connection(&self) -> anyhow::Result<MysqlClient, Error> {
        dotenvy::dotenv().ok();

        let result = super::ConfigFactory::get();
        if let Ok(config) = result {
            let ssl_mode = config.ssl;
            let db_port = config.port;
            let db_database = config.database;

            let mut db_user = "";
            let ref userResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                super::Config::USERNAME,
                &config.user,
            );

            if let Ok(user) = userResult {
                db_user = user;
            }

            let mut db_password = "";
            let ref pwdResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                super::Config::PASSWORD,
                &config.password,
            );

            if let Ok(pwd) = pwdResult {
                db_password = pwd;
            }

            let mut db_server = "";
            let ref serverResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                super::Config::DBSERVER,
                &config.dbserver,
            );

            if let Ok(server) = serverResult {
                db_server = server;
            }

            let mut db_database_name = "";
            let ref databaseNameResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                super::Config::DATABASENAME,
                &config.database_name,
            );
            if let Ok(databaseName) = databaseNameResult {
                db_database_name = databaseName;
            }

            let db_url = format!(
                "{}://{}:{}@{}:{}/{}{}",
                db_database, db_user, db_password, db_server, db_port, db_database_name, ssl_mode
            );

            let connectorResult = sqlx::mysql::MySqlPoolOptions::new()
                .max_connections(5)
                .acquire_slow_level(LevelFilter::Warn)
                .acquire_slow_threshold(Duration::from_secs(3))
                .connect(&db_url)
                .await;
            if let Ok(connector) = connectorResult {
                let connectorOptionsRef = connector.connect_options();
                let connectorOptions = connectorOptionsRef.as_ref()
                    as *const sqlx::mysql::MySqlConnectOptions
                    as *mut sqlx::mysql::MySqlConnectOptions;
                if let Some(options) = unsafe { connectorOptions.as_mut() } {
                    let opts = options
                        .clone()
                        .log_slow_statements(LevelFilter::Warn, Duration::from_secs(5));
                    connector.set_connect_options(opts);
                }
                return Ok(connector.into());
            } else {
                let clientResult = welds::connections::mysql::connect(&db_url).await;
                if let Ok(client) = clientResult {
                    return Ok(client);
                }
            }
        }

        Err(Error::PoolError)
    }
}
