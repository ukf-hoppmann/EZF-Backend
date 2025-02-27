#![allow(non_snake_case)]

use std::path::PathBuf;
use welds_connections::{mssql::MssqlClient, Error};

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
    pub(crate) async fn establish_connection(&self) -> anyhow::Result<MssqlClient, Error> {
        dotenvy::dotenv().ok();

        let result = super::ConfigFactory::get();
        if let Ok(config) = result {
            let ssl_mode = config.ssl;
            let db_port = config.port;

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
                //"server={},{};user id={};password={};database={};TrustServerCertificate={};",
                "server={},{};user id={};password={};database={};Trusted_Connection={};",
                db_server, db_port, db_user, db_password, db_database_name, ssl_mode
            );

            let clientResult = welds::connections::mssql::connect(&db_url).await;
            if let Ok(client) = clientResult {
                return Ok(client);
            }
        }

        Err(Error::PoolError)
    }
}
