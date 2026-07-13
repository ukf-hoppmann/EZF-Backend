//! This module provides functionality for configuring and managing Microsoft SQL Server (MsSql) database connections.
//!
//! # Modules
//!
//! - `Config`: Contains configuration structures and logic for MsSql connections.
//! - `Connector`: Handles the low-level connection logic to MsSql.
//! - `Engine`: Provides query execution and transaction management for MsSql.
//!
//! # MsSqlConfigFactory
//!
//! Provides a singleton-based configuration reader for MsSql. It ensures that configuration is read and instantiated only once per application lifecycle.
//!
//! ## Functions
//!
//! - `create(path: &str, json: &str) -> Result<Config, String>`: Creates and returns a `Config` instance from the provided path and JSON content.
//!
//! # MsSqlConnectionFactory
//!
//! (Enabled with the `db_mssql` feature)
//!
//! Provides a singleton-based connection manager for MsSql. Handles connection establishment, removal, and query execution (both synchronous and asynchronous).
//!
//! ## Functions
//!
//! - `getInstance() -> &'static SingletonReader`: Returns a singleton instance managing the MsSql connection.
//! - `establishConnector(config: &Config) -> anyhow::Result<MssqlClient, welds_connections::Error>`: Attempts to establish a new MsSql connection, retrying up to the configured maximum number of trials.
//! - `removeConnector() -> anyhow::Result<(), String>`: Closes the current MsSql connection if open.
//! - `fetchData<T>(...) -> anyhow::Result<Vec<DbState<T>>, WeldsError>`: Executes a query and returns typed results within a transaction (synchronous).
//! - `fetchDataAsync<T>(...) -> anyhow::Result<Vec<DbState<T>>, WeldsError>`: Executes a query and returns typed results within a transaction (asynchronous).
//! - `fetchDataSequentially(...) -> anyhow::Result<Vec<Row>, WeldsError>`: Executes a query and returns rows sequentially (synchronous).
//! - `fetchDataSequentiallyAsync(...) -> anyhow::Result<Vec<Row>, WeldsError>`: Executes a query and returns rows sequentially (asynchronous).
//! - `execute(...) -> anyhow::Result<ExecuteResult, WeldsError>`: Executes a non-query SQL command within a transaction (synchronous).
//! - `executeAsync(...) -> anyhow::Result<ExecuteResult, WeldsError>`: Executes a non-query SQL command within a transaction (asynchronous).
//! - `isConnected() -> bool`: Returns whether the MsSql connection is currently established.
//!
//! ## Internal Functions
//!
//! - `fetchMssqlConnection(config: &Config) -> anyhow::Result<MssqlClient, welds_connections::Error>`: Internal async function to establish a new MsSql connection and update the singleton state.

use welds::WeldsError;
pub mod Config;
pub(crate) mod Connector;
pub(crate) mod Engine;

pub trait SequentiallyData<T>: Sized {
    type Error;
    fn try_from(row: &T) -> anyhow::Result<Self, Self::Error>;
    fn from(err: welds_connections::Error) -> WeldsError {
        WeldsError::Database(err)
    }
}

pub(crate) mod MsSqlConfigFactory {
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use std::sync::{Mutex, OnceLock};

    pub(crate) struct SingletonReader {
        inner: Mutex<Config>,
    }

    pub(crate) fn create(path: &str, json: &str) -> Result<Config, String> {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();

        let parsed_config = Config::builder()
            .read_config(json)?
            .build(Some(path));

        let instance = INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(parsed_config.clone()),
        });

        instance
            .inner
            .lock()
            .map(|config| config.to_owned())
            .map_err(|error| error.to_string())
    }
}

#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlConnectionFactory {
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use crate::Database::MsSql::Connector::MsSqlConnection::DbConnection;
    use crate::Database::MsSql::Engine::ms_sql_query_factory::{ self };
    use crate::Database::MsSql::SequentiallyData;
    use crate::Database::SqlBuilder;
    use std::sync::{ Mutex, OnceLock };
    use welds::state::DbState;
    use welds::{ Client, Row, TransactStart, WeldsError };
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;
    use welds_connections::row::MssqlRowWrapper;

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
        let max_loop = config.max_connection_trials.max(1);
        let mut last_error: Option<welds_connections::Error> = None;

        for _ in 0..max_loop {
            match async_std::task::block_on(fetchMssqlConnection(config)) {
                Ok(client) if isConnected() => return Ok(client),
                Ok(client) => return Ok(client),
                Err(error) => last_error = Some(error),
            }
        }

        Err(welds_connections::Error::JsonParseError(
            "Error".to_string(),
            last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| "Could not establish MSSQL connection".to_string()),
        ))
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

    pub fn fetchData<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let s = getInstance();
        let _data = s.inner.lock().map_err(|error| {
            WeldsError::Other(anyhow::anyhow!("Database connection mutex poisoned: {}", error))
        })?;
        drop(_data);
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;

            let mut builder = SqlBuilder::new(sql);
            for param in params.into_iter() {
                builder.push_param(param.clone_box());
            }

            let result = ms_sql_query_factory::load_data::<T>(&builder, &transaction).await;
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
        let _data = s.inner.lock().map_err(|error| {
            WeldsError::Other(anyhow::anyhow!("Database connection mutex poisoned: {}", error))
        })?;
        drop(_data);

        let mut builder = SqlBuilder::new(sql);
        for param in params.into_iter() {
            builder.push_param(param.clone_box());
        }

        let result = ms_sql_query_factory::load_data::<T>(&builder, connector).await;
        result
    }

    pub(crate) fn fetchDataSequentially<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper>,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let s = getInstance();
        let _data = s.inner.lock().map_err(|error| {
            WeldsError::Other(anyhow::anyhow!("Database connection mutex poisoned: {}", error))
        })?;
        drop(_data);
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;

            let mut builder = SqlBuilder::new(sql);
            for param in params.into_iter() {
                builder.push_param(param.clone_box());
            }

            let result = ms_sql_query_factory::load_data_sequentially::<T>(
                &builder,
                &transaction
            ).await;
            if result.is_ok() {
                transaction.commit().await?;
            } else {
                transaction.rollback().await?;
            }

            result
        });
        result
    }

    pub(crate) async fn fetchDataSequentiallyAsync<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper>,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let s = getInstance();
        let _data = s.inner.lock().map_err(|error| {
            WeldsError::Other(anyhow::anyhow!("Database connection mutex poisoned: {}", error))
        })?;
        drop(_data);

        let mut builder = SqlBuilder::new(sql);
        for param in params.into_iter() {
            builder.push_param(param.clone_box());
        }

        ms_sql_query_factory::load_data_sequentially::<T>(&builder, connector).await
    }

    pub(crate) fn execute(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let s = getInstance();
        let _data = s.inner.lock().map_err(|error| {
            WeldsError::Other(anyhow::anyhow!("Database connection mutex poisoned: {}", error))
        })?;
        drop(_data);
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
        let _data = s.inner.lock().map_err(|error| {
            WeldsError::Other(anyhow::anyhow!("Database connection mutex poisoned: {}", error))
        })?;
        drop(_data);

        let mut builder = SqlBuilder::new(sql);
        for param in params.into_iter() {
            builder.push_param(param.clone_box());
        }

        let result = ms_sql_query_factory::execute(&builder, connector).await;
        result
    }

    pub(crate) fn isConnected() -> bool {
        let s = getInstance();
        s.inner
            .lock()
            .map(|data| data.connected)
            .unwrap_or(false)
    }

    async fn fetchMssqlConnection(
        config: &Config
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        let s = getInstance();
        let mut data = s.inner.lock().map_err(|error| {
            welds_connections::Error::JsonParseError(
                "Mutex".to_string(),
                error.to_string(),
            )
        })?;

        let connection_result = data.establish_connection(config).await;
        data.connected = connection_result.is_ok();
        connection_result
    }
}
