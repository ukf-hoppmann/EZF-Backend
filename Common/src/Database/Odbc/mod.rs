//! This module provides ODBC database connectivity and query execution utilities.
//!
//! # Modules
//! - `Connector`: Contains ODBC connection management logic.
//! - `Engine`: Contains query execution and data loading logic.
//!
//! # Traits
//! - [`Extract`]: Defines a method for extracting typed values from an ODBC cursor row.
//! - [`OdbcSupportedType`]: Trait for types that can be extracted from ODBC rows.
//!
//! # OdbcConnectionFactory (feature = "db_odbc")
//! Provides a singleton-based ODBC connection factory with retry logic, connection management, and query execution.
//!
//! ## Structs
//! - `SingletonReader`: Singleton wrapper holding a thread-safe ODBC connection.
//!
//! ## Functions
//! - `getInstance()`: Returns a reference to the singleton connection reader.
//! - `establishConnectorAutoCommitOn()`: Establishes a connection with autocommit enabled, with retry logic.
//! - `establishConnectorAutoCommitOff()`: Establishes a connection with autocommit disabled, with retry logic.
//! - `fetchData()`: Executes a query and loads results into a vector of a supported type.
//! - `execute()`: Executes a statement (with commit/rollback logic) on a connection with autocommit off.
//! - `isConnected()`: Checks if the singleton connection is currently established.
//!
//! ## Internal Functions
//! - `fetchOdbcConnection()`: Handles the actual connection establishment and updates connection state.
//!
//! # Errors
//! Most functions return `anyhow::Result` or propagate ODBC diagnostic records on failure.
//!
//! # Thread Safety
//! The singleton connection is protected by a `Mutex` to ensure safe concurrent access.
pub(crate) mod Connector;
pub(crate) mod Engine;
use odbc::safe::AutocommitMode;
#[cfg(feature = "db_odbc")]
use odbc::Cursor;
use std::error::Error;
#[cfg(feature = "db_odbc")]
pub trait Extract {
    fn extract<T>(&mut self, cols: i16) -> anyhow::Result<T, Box<dyn Error>>
    where
        T: OdbcSupportedType;
}
#[cfg(feature = "db_odbc")]
impl<'s, 'a: 's, S: 's, AC: AutocommitMode> Extract for Cursor<'s, 'a, 'a, S, AC> {
    fn extract<T>(&mut self, cols: i16) -> anyhow::Result<T, Box<dyn Error>>
    where
        T: OdbcSupportedType,
    {
        OdbcSupportedType::extract_from_row(self, cols)
    }
}
pub trait OdbcSupportedType
where
    Self: Sized,
{
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>>;
}

#[cfg(feature = "db_odbc")]
pub(crate) mod OdbcConnectionFactory {
    extern crate odbc;
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use crate::Database::Odbc::Connector::OdbcConnection::DbConnection;
    use crate::Database::Odbc::Engine::OdbcQueryFacotry::Execute;
    use crate::Database::Odbc::Engine::OdbcQueryFacotry::LoadData;
    use crate::Database::Odbc::OdbcSupportedType;
    use odbc::safe::AutocommitMode;
    use odbc::safe::AutocommitOff;
    use odbc::safe::AutocommitOn;
    use odbc::{Connection, DiagnosticRecord, Environment, OdbcType, Version3};
    use std::{error::Error, io};
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;
    use welds_connections::ExecuteResult;

    /*
     * This struct represents the singleton reader
     */
    pub(crate) struct SingletonReader {
        /*
         * This field represents the inner
         */
        inner: Mutex<DbConnection>,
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

    pub(crate) fn establishConnectorAutoCommitOn<'env>(
        env: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
        let mut result = DiagnosticRecord::empty();
        let max_loop = config.max_connection_trials.max(1);

        for attempt in 0..max_loop {
            match fetchOdbcConnection(env, config) {
                Ok(connection) => return Ok(connection),
                Err(error) => result = error,
            }

            if attempt + 1 < max_loop {
                std::thread::sleep(Duration::from_millis(3000));
            }
        }

        Err(result)
    }

    pub(crate) fn establishConnectorAutoCommitOff<'env>(
        env: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOff>, DiagnosticRecord> {
        let mut result = DiagnosticRecord::empty();
        let max_loop = config.max_connection_trials.max(1);

        for attempt in 0..max_loop {
            match fetchOdbcConnection(env, config) {
                Ok(connection) => return connection.disable_autocommit(),
                Err(error) => result = error,
            }

            if attempt + 1 < max_loop {
                std::thread::sleep(Duration::from_millis(3000));
            }
        }

        Err(result)
    }

    pub(crate) fn fetchData<T, AC>(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &Connection<'_, AC>,
    ) -> anyhow::Result<Vec<T>, Box<dyn Error>>
    where
        T: OdbcSupportedType,
        AC: AutocommitMode,
    {
        let s = getInstance();
        let _data = s.inner.lock().map_err(|error| -> Box<dyn Error> {
            Box::new(io::Error::new(io::ErrorKind::Other, error.to_string()))
        })?;
        drop(_data);

        LoadData::<T, AC>(sql, params, connector)
    }

    pub(crate) fn execute(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &mut Connection<'_, AutocommitOff>,
    ) -> anyhow::Result<ExecuteResult, Box<dyn Error>> {
        let s = getInstance();
        let _data = s.inner.lock().map_err(|error| -> Box<dyn Error> {
            Box::new(io::Error::new(io::ErrorKind::Other, error.to_string()))
        })?;
        drop(_data);

        let result = Execute(sql, params, connector);
        if result.is_ok() {
            connector.commit()?;
        } else {
            connector.rollback()?;
        }
        result
    }

    pub(crate) fn isConnected() -> bool {
        let s = getInstance();
        s.inner
            .lock()
            .map(|data| data.connected)
            .unwrap_or(false)
    }

    fn fetchOdbcConnection<'env>(
        env: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
        let s = getInstance();
        let Ok(mut data) = s.inner.lock() else {
            return Err(DiagnosticRecord::empty());
        };

        data.connected = false;
        let connectionResult = data.establish_connection(env, config);
        data.connected = connectionResult.is_ok();

        connectionResult
    }
}
