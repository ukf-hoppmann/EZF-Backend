//! This module provides configuration and connection management for Microsoft SQL Server (MsSql) databases.
//!
//! # Modules
//!
//! - `Config`: Contains configuration structures and logic for MsSql.
//! - `Connector`: Handles the connection logic to MsSql databases.
//! - `Engine`: Provides query execution and engine-specific logic.
//!
//! # MsSqlConfigFactory
//!
//! Provides a singleton-based configuration loader for MsSql. Ensures that configuration is loaded only once and is thread-safe.
//!
//! ## Functions
//!
//! - `create(path: &str, json: &str) -> Result<Config, String>`: Loads and returns the MsSql configuration from the provided path and JSON content. Returns an error if loading fails.
//!
//! # MsSqlConnectionFactory
//!
//! Provides singleton-based connection management for MsSql, including connection establishment, testing, and query execution (both synchronous and asynchronous).
//!
//! ## Functions
//!
//! - `testConnection(config: &Config) -> bool`: Tests if a connection can be established with the provided configuration.
//! - `establishODBCConnector(env: &Environment<Version3>, config: &Config) -> anyhow::Result<Connection<AutocommitOn>, welds_connections::Error>`: Establishes an ODBC connection to MsSql, retrying up to the configured maximum number of attempts.
//! - `establishConnector(config: &Config) -> anyhow::Result<MssqlClient, welds_connections::Error>`: Establishes a Welds-based MsSql connection, retrying up to the configured maximum number of attempts.
//! - `removeConnector() -> anyhow::Result<(), String>`: Closes the current database connection if open.
//! - `fetchData<T>(...) -> anyhow::Result<Vec<DbState<T>>, WeldsError>`: Fetches data from the database synchronously.
//! - `fetchDataAsync<T>(...) -> anyhow::Result<Vec<DbState<T>>, WeldsError>`: Fetches data from the database asynchronously.
//! - `execute(...) -> anyhow::Result<ExecuteResult, WeldsError>`: Executes a query with transaction support synchronously.
//! - `executeAsync(...) -> anyhow::Result<ExecuteResult, WeldsError>`: Executes a query asynchronously.
//!
//! ## Internal Functions
//!
//! - `fetchMssqlConnection(config: &Config)`: Establishes and returns a MsSql connection, updating the singleton state.
//! - `fetchMssqlConnectionODBC(env: &Environment<Version3>, config: &Config)`: Establishes and returns an ODBC connection, updating the singleton state.
//! - `isConnected() -> bool`: Returns whether the singleton connection is currently established.
//!
//! # Thread Safety
//!
//! All singleton access is protected by `Mutex` to ensure thread safety.
//!
//! # Error Handling
//!
//! Most functions return `Result` types, propagating errors from underlying connection or configuration logic.

use crate::combine;
pub mod Config;
pub(crate) mod Connector;
pub(crate) mod Engine;

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum SortRule {
        #[default]
        Unknown = 0x0,
        ASC = 0x1,
        DESC = 0x2,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum LogicalConjunctionKey {
        #[default]
        Unknown = 0x0,
        AND = 0x1,
        OR = 0x2,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum FilterFunctionKey {
        #[default]
        Unknown = 0x0,
        CONTAINS = 0x1,
        DOESNOTCONTAIN = 0x2,
        EQUALS = 0x3,
        DOESNOTEQUAL = 0x4,
        BEGINSWITH = 0x5,
        ENDSWITH = 0x6,
        BLANK = 0x7,
        NOTBLANK = 0x8,
    }
}

pub(crate) const FILTER_CONTAINS_PART: &'static str = "LIKE '%{}%'";
pub(crate) const FILTER_NOTCONTAINS_PART: &'static str = "NOT LIKE '%{}%'";
pub(crate) const FILTER_EQUALS_PART: &'static str = "= '{}'";
pub(crate) const FILTER_NOTEQUALS_PART: &'static str = "!= '{}'";
pub(crate) const FILTER_BEGINSWITH_PART: &'static str = "LIKE '{}%'";
pub(crate) const FILTER_ENDSWITH_PART: &'static str = "LIKE '%{}'";
pub(crate) const FILTER_BLANK_PART: &'static str = "IS NULL OR {} = ''";
pub(crate) const FILTER_NOTBLANK_PART: &'static str = "IS NOT NULL OR {} != ''";
pub(crate) const FILTER_STARTROW_PART: &'static str = "OFFSET {} ROWS";
pub(crate) const FILTER_ENDROW_PART: &'static str = "FETCH NEXT {} ROWS ONLY";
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
