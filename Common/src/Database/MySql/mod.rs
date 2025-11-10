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

pub(crate) mod MySqlConfigFactory {
    use crate::Database::MySql::Config::MySqlConfig::Config;
    use std::sync::{Mutex, OnceLock};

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
    fn getInstance(appdir: Option<&str>, contents: &str) -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(
                Config::builder()
                    .read_config(contents)
                    .unwrap()
                    .build(appdir),
            ),
        })
    }

    pub(crate) fn create(path: &str, json: &str) -> Result<Config, String> {
        let s = getInstance(Some(path), json);
        let config_mutex = s.inner.lock();
        if config_mutex.is_ok() {
            let config = config_mutex.unwrap().to_owned();
            return Ok(config);
        } else {
            Err(config_mutex.err().unwrap().to_string())
        }
    }
}

#[cfg(feature = "db_mysql")]
pub(crate) mod MySqlConnectionFactory {
    use crate::Database::MySql::Config::MySqlConfig::Config;
    use crate::Database::MySql::Connector::MySqlConnection::DbConnection;
    use crate::Database::MySql::Engine::MySqlQueryFactory;
    use sqlx::prelude::FromRow;
    use std::sync::{Mutex, OnceLock};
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
        config: &Config,
    ) -> anyhow::Result<MysqlClient, welds_connections::Error> {
        let mut counter: u16 = 0;
        let maxLoop;
        let mut err = Err(welds_connections::Error::InvalidDatabaseUrl);

        maxLoop = config.max_connection_trials;
        loop {
            let result = async_std::task::block_on(async {
                let result = fetchMysqlConnection(config).await;
                result
            });

            let s = getInstance();
            let data = s.inner.lock().unwrap();

            if result.is_ok() {
                if data.connected {
                    let connector = result.unwrap();
                    return Ok(connector);
                }
            } else {
                err = Err(welds_connections::Error::JsonParseError(
                    "Error".to_string(),
                    result.as_ref().err().as_ref().unwrap().to_string(),
                ));
                return err;
            }

            counter += 1;
            if counter >= maxLoop {
                break;
            }

            std::thread::sleep(Duration::from_millis(3000));
        }

        err
    }

    pub(crate) fn removeConnector() -> anyhow::Result<(), String> {
        let s = getInstance();
        let mut data = s.inner.lock().unwrap();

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
        connector: &mut MysqlClient,
    ) -> anyhow::Result<Vec<T>, welds_connections::Error>
    where
        T: for<'r> FromRow<'r, sqlx::mysql::MySqlRow> + Unpin + Send + Sync,
    {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = async_std::task::block_on(async {
            let result = MySqlQueryFactory::LoadData::<T>(
                resourceOption,
                sqlWhereclauseOption,
                sqlLimitOption,
                connector,
            )
            .await;
            result
        });

        result
    }

    pub(crate) fn isConnected() -> bool {
        let s = getInstance();
        let data = s.inner.lock().unwrap();
        data.connected
    }

    async fn fetchMysqlConnection(config: &Config) -> anyhow::Result<MysqlClient, String> {
        let s = getInstance();
        let mut data = s.inner.lock().unwrap();

        let connectionResult = data.establish_connection(config).await;
        data.connected = connectionResult.is_ok();

        if data.connected {
            return Ok(connectionResult.unwrap());
        } else {
            return Err(connectionResult.err().unwrap().to_string());
        }
    }
}
