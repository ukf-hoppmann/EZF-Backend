//! This module provides MySQL database configuration and connection management utilities.
//!
//! # Modules
//!
//! - `Config`: Contains configuration structures and logic for MySQL.
//! - `Connector`: Handles low-level MySQL connection logic.
//! - `Engine`: Provides query execution and related utilities.
//!
//! # MySqlConfigFactory
//!
//! Provides a singleton-based configuration reader for MySQL settings.
//!
//! ## Structs
//!
//! - `SingletonReader`: Wraps a `Mutex<Config>` to provide thread-safe access to the configuration.
//!
//! ## Functions
//!
//! - `getInstance`: Returns a static singleton instance of the configuration reader, initializing it if necessary.
//! - `create`: Initializes the singleton configuration from a given path and JSON string, returning a `Config` or error.
//!
//! # MySqlConnectionFactory (requires `db_mysql` feature)
//!
//! Provides singleton-based management of MySQL database connections.
//!
//! ## Structs
//!
//! - `SingletonReader`: Wraps a `Mutex<DbConnection>` to provide thread-safe access to the database connection.
//!
//! ## Functions
//!
//! - `getInstance`: Returns a static singleton instance of the connection manager.
//! - `establishConnector`: Attempts to establish a MySQL connection using the provided configuration, with retry logic.
//! - `removeConnector`: Closes the current database connection if open.
//! - `fetchData`: Loads data from the database using the provided query options and connection.
//! - `isConnected`: Returns whether the database connection is currently established.
//! - `fetchMysqlConnection`: Internal async function to establish a MySQL connection and update connection state.
pub mod Config;
pub(crate) mod Connector;
pub(crate) mod Engine;

#[allow(unused)]
pub(crate) mod MySqlConfigFactory {
    use crate::Database::MySql::Config::MySqlConfig::Config;
    use std::sync::{ Mutex, OnceLock };

    pub(crate) struct SingletonReader {
        inner: Mutex<Config>,
    }

    ///Function to create the singelton for the configuration
    ///
    /// # Arguemnts
    ///
    /// * `contents` - as `String` that is the content of the configuration-file
    ///
    /// # Return
    ///
    /// * `SingletonReader`
    fn getInstance(config: Config) -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(config),
        })
    }

    pub(crate) fn create(path: &str, json: &str) -> Result<Config, String> {
        let config = Config::builder().read_config(json)?.build(Some(path));

        let s = getInstance(config);
        s.inner
            .lock()
            .map(|config| config.to_owned())
            .map_err(|error| error.to_string())
    }
}

#[cfg(feature = "db_mysql")]
pub(crate) mod MySqlConnectionFactory {
    use crate::Database::MySql::Config::MySqlConfig::Config;
    use crate::Database::MySql::Connector::MySqlConnection::DbConnection;
    use crate::Database::MySql::Engine::MySqlQueryFactory;
    use sqlx::prelude::FromRow;
    use std::sync::{ Mutex, OnceLock };
    use std::time::Duration;
    use welds_connections::mysql::MysqlClient;

    /*
     * This struct represents the singleton reader
     */
    pub(crate) struct SingletonReader {
        /*
         * This field represents the inner
         */
        pub inner: Mutex<DbConnection>,
    }

    /*
     * This function returns the instance
     */
    pub(crate) fn getInstance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(DbConnection::default()),
        })
    }

    pub(crate) fn establishConnector(
        config: &Config
    ) -> anyhow::Result<MysqlClient, welds_connections::Error> {
        let max_loop = config.max_connection_trials.max(1);
        let mut last_error = "Could not establish MySQL connection".to_string();

        for attempt in 0..max_loop {
            match async_std::task::block_on(fetchMysqlConnection(config)) {
                Ok(client) if isConnected() => {
                    return Ok(client);
                }
                Ok(client) => {
                    return Ok(client);
                }
                Err(error) => {
                    last_error = error;
                }
            }

            if attempt + 1 < max_loop {
                std::thread::sleep(Duration::from_millis(3000));
            }
        }

        Err(welds_connections::Error::JsonParseError("Error".to_string(), last_error))
    }

    pub(crate) fn removeConnector() -> anyhow::Result<(), String> {
        let s = getInstance();
        let mut data = s.inner.lock().map_err(|error| error.to_string())?;

        if data.connected {
            data.connected = false;
            return Ok(());
        }

        Err("Database already closed.".to_string())
    }

    pub(crate) fn fetchData<T>(
        resourceOption: Option<&String>,
        sqlWhereclauseOption: Option<&String>,
        sqlLimitOption: Option<&String>,
        connector: &mut MysqlClient
    ) -> anyhow::Result<Vec<T>, welds_connections::Error>
        where T: for<'r> FromRow<'r, sqlx::mysql::MySqlRow> + Unpin + Send + Sync
    {
        let s = getInstance();
        let _data = s.inner
            .lock()
            .map_err(|error| {
                welds_connections::Error::JsonParseError("Mutex".to_string(), error.to_string())
            })?;
        drop(_data);
        let result = async_std::task::block_on(async {
            let result = MySqlQueryFactory::LoadData::<T>(
                resourceOption,
                sqlWhereclauseOption,
                sqlLimitOption,
                connector
            ).await;
            result
        });

        result
    }

    pub(crate) fn isConnected() -> bool {
        let s = getInstance();
        s.inner
            .lock()
            .map(|data| data.connected)
            .unwrap_or(false)
    }

    async fn fetchMysqlConnection(config: &Config) -> anyhow::Result<MysqlClient, String> {
        let s = getInstance();
        let mut data = s.inner.lock().map_err(|error| error.to_string())?;

        match data.establish_connection(config).await {
            Ok(client) => {
                data.connected = true;
                Ok(client)
            }
            Err(error) => {
                data.connected = false;
                Err(error.to_string())
            }
        }
    }
}
