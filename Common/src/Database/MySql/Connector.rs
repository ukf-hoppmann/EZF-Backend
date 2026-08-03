#![allow(non_snake_case)]
/// Establishes a MySQL database connection using configuration parameters.
///
/// This asynchronous function reads database connection details from the provided configuration,
/// resolves placeholder values from an INI file, constructs a connection URL, and establishes
/// a connection to the MySQL database using the welds connection library.
///
/// # Arguments
///
/// * `&self` - Reference to the DbConnection instance
/// * `config: &Config` - Reference to the MySqlConfig containing connection parameters including:
///   - `ssl`: SSL mode configuration
///   - `port`: Database port number
///   - `database`: Database type identifier
///   - `placeholderinifile`: Path to INI file for placeholder substitution
///   - `user`: Database username (or placeholder key)
///   - `password`: Database password (or placeholder key)
///   - `dbserver`: Database server address (or placeholder key)
///   - `database_name`: Database name (or placeholder key)
///
/// # Returns
///
/// * `Ok(MysqlClient)` - Successfully established MySQL connection as a MysqlClient
/// * `Err(Error::PoolError)` - Failed to establish database connection
///
/// # Errors
///
/// Returns an error if:
/// - The connection URL cannot be established with the database
/// - Placeholder resolution fails (function continues with config fallback)
///
/// # Environment
///
/// Loads environment variables from a `.env` file via `dotenvy::dotenv()`
///
/// # Example
///
/// ```ignore
/// let config = Config::default();
/// let connection = db_connection.establish_connection(&config).await?;
/// ```
#[cfg(feature = "db_mysql")]
pub(crate) mod MySqlConnection {
    use crate::Database::{
        MySql::Config::MySqlConfig::Config,
        DATABASENAME,
        DBSERVER,
        PASSWORD,
        USERNAME,
    };
    use log::LevelFilter;
    use sqlx::ConnectOptions;
    use std::{ path::PathBuf, time::Duration };
    use welds_connections::{ mysql::MysqlClient, Error };

    /// Struct for the database connection
    #[derive(Default)]
    pub(crate) struct DbConnection {
        pub(crate) connected: bool,
    }

    impl DbConnection {
        pub(crate) async fn establish_connection(
            &self,
            config: &Config
        ) -> anyhow::Result<MysqlClient, Error> {
            dotenvy::dotenv().ok();

            let ssl_mode = &config.ssl;
            let db_port = &config.port;
            let db_database = &config.database;

            let mut db_user = "";
            let ref userResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                USERNAME,
                &config.user
            );

            if let Ok(user) = userResult {
                db_user = user;
            }

            let mut db_password = "";
            let ref pwdResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                PASSWORD,
                &config.password
            );

            if let Ok(pwd) = pwdResult {
                db_password = pwd;
            }

            let mut db_server = "";
            let ref serverResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                DBSERVER,
                &config.dbserver
            );

            if let Ok(server) = serverResult {
                db_server = server;
            }

            let mut db_database_name = "";
            let ref databaseNameResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                DATABASENAME,
                &config.database_name
            );
            if let Ok(databaseName) = databaseNameResult {
                db_database_name = databaseName;
            }

            let db_url = format!(
                "{}://{}:{}@{}:{}/{}{}",
                db_database,
                db_user,
                db_password,
                db_server,
                db_port,
                db_database_name,
                ssl_mode
            );

            let clientResult = welds::connections::mysql::connect(&db_url).await;
            if let Ok(client) = clientResult {
                let pool = client.as_sqlx_pool();
                let opts = (*pool.connect_options())
                    .clone()
                    .log_slow_statements(LevelFilter::Warn, Duration::from_secs(5));
                pool.set_connect_options(opts);
                return Ok(pool.clone().into());
            }

            Err(Error::PoolError)
        }
    }
}
