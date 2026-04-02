//! This module provides functionality for configuring and managing Microsoft SQL Server (MsSql) database connections.
//!
//! # Modules
//!
//! - `Config`: Contains configuration structures and logic for MsSql connections.
//! - `Connector`: Handles the low-level connection logic to MsSql.
//! - `Engine`: Provides query and execution logic for MsSql.
//!
//! # MsSqlConfigFactory
//!
//! Provides a singleton-based configuration reader for MsSql. It ensures that configuration is read and instantiated only once per application lifecycle.
//!
//! ## Functions
//!
//! - `create(path: &str, json: &str) -> Result<Config, String>`: Creates and returns a `Config` instance from the given path and JSON contents, using a singleton pattern.
//!
//! # MsSqlConnectionFactory (enabled with `db_mssql` feature)
//!
//! Provides a singleton-based connection manager for MsSql, including connection establishment, removal, and data/query execution.
//!
//! ## Functions
//!
//! - `getInstance() -> &'static SingletonReader`: Returns the singleton instance managing the MsSql connection.
//! - `establishConnector(config: &Config) -> anyhow::Result<MssqlClient, welds_connections::Error>`: Attempts to establish a new MsSql connection using the provided configuration, retrying up to the configured maximum number of trials.
//! - `removeConnector() -> anyhow::Result<(), String>`: Closes the current MsSql connection if it is open.
//! - `fetchData<T>(...) -> anyhow::Result<Vec<DbState<T>>, WeldsError>`: Synchronously fetches data from the database using the provided SQL and parameters, within a transaction.
//! - `fetchDataAsync<T>(...) -> anyhow::Result<Vec<DbState<T>>, WeldsError>`: Asynchronously fetches data from the database using the provided SQL and parameters.
//! - `execute(...) -> anyhow::Result<ExecuteResult, WeldsError>`: Synchronously executes a SQL statement within a transaction.
//! - `executeAsync(...) -> anyhow::Result<ExecuteResult, WeldsError>`: Asynchronously executes a SQL statement.
//! - `isConnected() -> bool`: Returns whether the current MsSql connection is active.
//!
//! ## Internal Functions
//!
//! - `fetchMssqlConnection(config: &Config) -> anyhow::Result<MssqlClient, welds_connections::Error>`: Internal async function to establish a new MsSql connection and update the connection state.
pub mod Config;
pub(crate) mod Connector;
pub(crate) mod Engine;

pub(crate) mod MsSqlConfigFactory {
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use std::sync::{ Mutex, OnceLock };

    pub(crate) struct SingletonReader {
        inner: Mutex<Config>,
    }

    fn getInstance(appdir: Option<&str>, contents: &str) -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(Config::builder().read_config(contents).unwrap().build(appdir)),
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

#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlConnectionFactory {
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use crate::Database::MsSql::Connector::MsSqlConnection::DbConnection;
    use crate::Database::MsSql::Engine::ms_sql_query_factory::{ self };
    use crate::Database::SqlBuilder;
    use std::sync::{ Mutex, OnceLock };
    use welds::state::DbState;
    use welds::{ Client, Row, TransactStart, WeldsError };
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;

    pub(crate) struct SingletonReader {
        pub inner: Mutex<DbConnection>,
    }

    pub(crate) fn getInstance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(DbConnection::default()),
        })
    }

    pub(crate) fn establishConnector(
        config: &Config
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        let mut counter: u16 = 0;
        let maxLoop = config.max_connection_trials;

        let mut result;
        loop {
            result = async_std::task::block_on(async {
                let result = fetchMssqlConnection(config).await;
                result
            });

            if result.is_ok() && isConnected() {
                break;
            }

            counter += 1;
            if counter >= maxLoop {
                result = Err(
                    welds_connections::Error::JsonParseError(
                        "Error".to_string(),
                        result.as_ref().err().as_ref().unwrap().to_string()
                    )
                );
                break;
            }
        }

        result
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

    pub fn fetchData<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;

            let mut builder = SqlBuilder::new(sql);
            for param in params.into_iter() {
                builder.push_param(param.clone_box());
            }

            let result = ms_sql_query_factory::load_data::<T>(&builder, connector).await;
            if result.is_ok() {
                transaction.commit().await?;
            } else {
                transaction.rollback().await?;
            }
            result
        });

        result
    }

    pub(crate) async fn fetchDataAsync<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();

        let mut builder = SqlBuilder::new(sql);
        for param in params.into_iter() {
            builder.push_param(param.clone_box());
        }

        let result = ms_sql_query_factory::load_data::<T>(&builder, connector).await;
        result
    }

    pub(crate) fn execute(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;

            let mut builder = SqlBuilder::new(sql);
            for param in params.into_iter() {
                builder.push_param(param.clone_box());
            }

            let result = ms_sql_query_factory::execute(&builder, &transaction).await;
            if result.is_ok() {
                transaction.commit().await?;
            } else {
                transaction.rollback().await?;
            }
            result
        });

        result
    }

    pub(crate) async fn executeAsync(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();

        let mut builder = SqlBuilder::new(sql);
        for param in params.into_iter() {
            builder.push_param(param.clone_box());
        }

        let result = ms_sql_query_factory::execute(&builder, connector).await;
        result
    }

    pub(crate) fn isConnected() -> bool {
        let s = getInstance();
        let data = s.inner.lock().unwrap();
        data.connected
    }

    async fn fetchMssqlConnection(
        config: &Config
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        let s = getInstance();
        let mut data = s.inner.lock().unwrap();

        let connectionResult = data.establish_connection(config).await;
        data.connected = connectionResult.is_ok();

        if data.connected {
            return Ok(connectionResult.unwrap());
        } else {
            return Err(connectionResult.err().unwrap());
        }
    }
}
