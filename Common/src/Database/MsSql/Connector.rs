#![allow(non_snake_case)]

/// Struct representing a database connection to MS SQL Server.
///
/// # Fields
/// - `connected`: Indicates if the connection is established.
///
/// # Safety
/// This struct is marked as `Send` and `Sync` to allow safe sharing across threads.
///
/// # Methods
/// - `establish_connection`: Asynchronously establishes a connection to the database using configuration values,
///   including support for placeholder substitution and TLS settings. Returns a `MssqlClient` on success.
/// - `establish_odbc_connection`: Asynchronously establishes an ODBC connection using configuration values,
///   including support for placeholder substitution. Returns an ODBC `Connection` on success.
///
/// # Errors
/// Both connection methods return an error if the connection cannot be established.
///
/// # Example
/// ```rust
/// let db_conn = DbConnection::default();
/// let client = db_conn.establish_connection(&config).await?;
/// ```
extern crate odbc;
#[cfg(feature = "odbc")]
use dyn_fmt::AsStrFormatExt;
#[cfg(feature = "odbc")]
use odbc::{safe::AutocommitOn, Connection, DiagnosticRecord, Environment, Version3};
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
        config: &super::Config::Config,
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

    #[cfg(feature = "odbc")]
    pub(crate) async fn establish_odbc_connection<'env>(
        &self,
        env: &'env Environment<Version3>,
        config: &super::Config::Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
        dotenvy::dotenv().ok();

        let db_port = &config.port;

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

        let db_connection_string = config.connection_string.clone().unwrap_or_else(|| {
            "Uid={};Pwd={};Server={},{};Database={};Driver={{ODBC Driver 18 for SQL Server}};TrustServerCertificate=Yes"
                .to_string()
        });

        let connectionStr = db_connection_string.format([
            db_user,
            db_password,
            db_server,
            db_port,
            db_database_name,
        ]);

        let conn = env.connect_with_connection_string(&connectionStr);
        conn
    }
}
