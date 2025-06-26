#![allow(non_snake_case)]
/// Module providing ODBC database connection functionality.
///
/// This module defines the `DbConnection` struct and its associated methods for establishing
/// a connection to a database using ODBC. It supports configuration via environment variables
/// and placeholder substitution from an ini file.
///
/// # Features
/// - Only compiled if the `db_odbc` feature is enabled.
///
/// # Structs
/// - `DbConnection`: Represents the state of a database connection.
///
/// # Safety
/// - `DbConnection` is marked as `Send` and `Sync` for safe usage across threads.
///
/// # Methods
/// - `establish_connection`: Asynchronously establishes a connection to the database using the provided
///   environment and configuration. Supports placeholder substitution for sensitive information such as
///   username, password, server, and database name.
///
/// # Errors
/// Returns an `anyhow::Result` with a possible `DiagnosticRecord` error if the connection fails.
///
/// # Dependencies
/// - Uses the `odbc` crate for ODBC operations.
/// - Uses the `dyn_fmt` crate for formatting connection strings.
/// - Loads environment variables using the `dotenvy` crate.
#[cfg(feature = "db_odbc")]
pub(crate) mod OdbcConnection {
    use crate::Database::{
        MsSql::Config::MsSqlConfig::Config, DATABASENAME, DBSERVER, PASSWORD, USERNAME,
    };
    use dyn_fmt::AsStrFormatExt;
    use odbc::{safe::AutocommitOn, Connection, DiagnosticRecord, Environment, Version3};
    use std::path::PathBuf;
    extern crate odbc;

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
        pub(crate) fn establish_connection<'env>(
            &self,
            env: &'env Environment<Version3>,
            config: &Config,
        ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
            dotenvy::dotenv().ok();

            let db_port = &config.port;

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
}
