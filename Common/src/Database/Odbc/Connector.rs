#![allow(non_snake_case)]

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
        pub(crate) async fn establish_connection<'env>(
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
