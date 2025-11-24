//! # MsSql Module
//!
//! This module provides the core functionality for interacting with a Microsoft SQL Server database.
//! It includes configuration management, connection handling, query execution, and utility constants
//! for building SQL queries. The module is organized into several submodules and exposes a set of
//! constants and functions for use throughout the application.
//!
//! ## Modules
//!
//! - `Config`: Handles configuration for the MsSql connection.
//! - `Connector`: Manages the database connection logic.
//! - `Engine`: Provides query building and execution utilities.
//!
//! ## Constants
//!
//! A set of SQL query fragments and filter patterns used for dynamic query construction, such as
//! `FILTER_CONTAINS_PART`, `ORDER_BY_PART`, and others.
//!
//! ## MsSqlConfigFactory
//!
//! Provides a singleton pattern for reading and storing MsSql configuration. Includes functions to
//! create and retrieve the configuration instance in a thread-safe manner.
//!
//! ## MsSqlConnectionFactory (feature = "db_mssql")
//!
//! Handles the creation and management of MsSql database connections using a singleton pattern.
//! Provides synchronous and asynchronous methods for executing queries and fetching data, as well as
//! transaction management. Includes utility functions to check connection status and remove connectors.
//!
//! ## Usage
//!
//! Import the required submodules and use the provided functions to configure, connect, and interact
//! with a Microsoft SQL Server database in a thread-safe and efficient manner.
//!
//! ## Safety & Concurrency
//!
//! The module uses `Mutex` and `OnceLock` to ensure thread-safe access to configuration and connection
//! singletons. All database operations are protected by mutexes to prevent concurrent access issues.
//!
//! ## Features
//!
//! - Thread-safe singleton configuration and connection management
//! - Synchronous and asynchronous query execution
//! - Transaction support for data operations
//! - Utility constants for dynamic SQL query construction
//!
//! ## Errors
//!
//! Functions return `Result` types to handle errors gracefully, including connection failures and
//! configuration issues.
use crate::combine;
pub mod Config;
pub(crate) mod Connector;
pub(crate) mod Engine;

pub(crate) const VIEW_FIELD_ID_PART: &'static str = "f.id = '{}'";
pub(crate) const VIEW_FORM_VALUE_PART: &'static str =
    "'{}' IN (SELECT id FROM @filteredFields) AND {}";
pub(crate) const VIEW_FORM_WHERECLAUSE_PART1: &'static str = "id IN (SELECT id FROM {})";
pub(crate) const VIEW_FORM_WHERECLAUSE_PART2: &'static str =
    "formvalueId IN (SELECT formvalueId FROM {})";

pub(crate) const FILTER_CONTAINS_PART: &'static str = "LIKE '%{}%'";
pub(crate) const FILTER_NOTCONTAINS_PART: &'static str = "NOT LIKE '%{}%'";
pub(crate) const FILTER_EQUALS_PART: &'static str = "= '{}'";
pub(crate) const FILTER_NOTEQUAL_PART: &'static str = "!= '{}'";
pub(crate) const FILTER_STARTSWITH_PART: &'static str = "LIKE '{}%'";
pub(crate) const FILTER_ENDSWITH_PART: &'static str = "LIKE '%{}'";
pub(crate) const FILTER_LESS_PART: &'static str = "< '{}'";
pub(crate) const FILTER_LESS_OR_EQUAL_PART: &'static str = "<= '{}'";
pub(crate) const FILTER_GREATER_PART: &'static str = "> '{}'";
pub(crate) const FILTER_GREATER_OR_EQUAL_PART: &'static str = ">= '{}'";
pub(crate) const FILTER_TRUE_PART: &'static str = "= 1";
pub(crate) const FILTER_FALSE_PART: &'static str = "= 0";
pub(crate) const _FILTER_BLANK_PART: &'static str = "IS NULL";
pub(crate) const FILTER_NOTBLANK_PART: &'static str = "IS NOT NULL";
pub(crate) const STARTROW_PART: &'static str = "OFFSET {} ROWS";
pub(crate) const ENDROW_PART: &'static str = "FETCH NEXT {} ROWS ONLY";

pub(crate) const ORDER_BY_PART: &'static str = "ORDER BY {}";
pub(crate) const SORT_ASC_PART: &'static str = combine!(ORDER_BY_PART, " ASC");
pub(crate) const SORT_DESC_PART: &'static str = combine!(ORDER_BY_PART, " DESC");

pub(crate) mod MsSqlConfigFactory {
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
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

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    ///
    /// # Errors
    ///
    /// This function will return an error if .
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
    use crate::Database::MsSql::Engine::MsSqlQueryFactory;
    use std::sync::{Mutex, OnceLock};
    use welds::state::DbState;
    use welds::{Client, Row, TransactStart, WeldsError};
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;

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
                result = Err(welds_connections::Error::JsonParseError(
                    "Error".to_string(),
                    result.as_ref().err().as_ref().unwrap().to_string(),
                ));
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

    /// Getter-function for database fetch data
    ///
    /// # Return
    ///
    /// * `connector` - as a MssqlConnection
    pub fn fetchData<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;
            let result = MsSqlQueryFactory::LoadData::<T>(sql, params, connector).await;
            if result.is_ok() {
                transaction.commit().await?;
            } else {
                transaction.rollback().await?;
            }
            result
        });

        result
    }

    /// Getter-function for database fetch data asynchronous
    ///
    /// # Return
    ///
    /// * `connector` - as a MssqlConnection
    pub(crate) async fn fetchDataAsync<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = MsSqlQueryFactory::LoadData::<T>(sql, params, connector).await;
        result
    }

    /// Execute function for database include transaction mechanism
    ///
    /// # Return
    ///
    /// * `connector` - as a MssqlConnection
    pub(crate) fn execute(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient,
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;
            let result = MsSqlQueryFactory::Execute(sql, params, &transaction).await;
            if result.is_ok() {
                transaction.commit().await?;
            } else {
                transaction.rollback().await?;
            }
            result
        });

        result
    }

    /// Execute function for database asynchronous
    ///
    /// # Return
    ///s
    /// * `connector` - as a MssqlConnection
    pub(crate) async fn executeAsync(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client,
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = MsSqlQueryFactory::Execute(sql, params, connector).await;
        result
    }

    pub(crate) fn isConnected() -> bool {
        let s = getInstance();
        let data = s.inner.lock().unwrap();
        data.connected
    }

    /// Getter-function for the database connection to read it from all over the code by calling the singelton
    ///
    /// # Return
    ///
    /// * `connection` - as a MssqlConnection
    async fn fetchMssqlConnection(
        config: &Config,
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
