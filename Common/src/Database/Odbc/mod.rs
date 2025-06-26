//! This module provides ODBC database connectivity and data extraction utilities.
//!
//! # Modules
//! - `Connector`: Handles ODBC connection management.
//! - `Engine`: Provides query execution and data loading mechanisms.
//!
//! # Traits
//! - `Extract`: Defines a method to extract a supported type from an ODBC cursor row.
//! - `OdbcSupportedType`: Trait for types that can be extracted from an ODBC cursor row.
//!
//! # OdbcConnectionFactory (feature = "db_odbc")
//! Provides a singleton-based ODBC connection factory with connection retry logic, data fetching, and connection state management.
//!
//! ## Structs
//! - `SingletonReader`: Singleton wrapper for a thread-safe ODBC connection.
//!
//! ## Functions
//! - `getInstance()`: Returns a reference to the singleton ODBC connection reader.
//! - `establishConnector()`: Establishes a new ODBC connection with retry logic based on configuration.
//! - `fetchData()`: Executes a query and extracts results into a vector of supported types.
//! - `isConnected()`: Checks if the singleton connection is currently established.
//!
//! ## Internal Functions
//! - `fetchOdbcConnection()`: Asynchronously establishes a new ODBC connection and updates the singleton state.
//!
//! # Usage
//! This module is intended for internal use within the database abstraction layer, providing safe and ergonomic ODBC access.
pub(crate) mod Connector;
pub(crate) mod Engine;

use std::error::Error;

use odbc::{safe::AutocommitMode, Cursor};

pub trait Extract {
    fn extract<T>(&mut self, cols: i16) -> anyhow::Result<T, Box<dyn Error>>
    where
        T: OdbcSupportedType;
}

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
    use std::error::Error;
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

        let mut counter: u16 = 0;
        let maxLoop;
        maxLoop = config.max_connection_trials;

        loop {
            let connectionResult = fetchOdbcConnection(env, config);
            if let Ok(res) = connectionResult {
                return Ok(res);
            }

            counter += 1;
            if counter >= maxLoop {
                break;
            }

            result = connectionResult.err().unwrap();

            std::thread::sleep(Duration::from_millis(3000));
        }

        Err(result)
    }

    pub(crate) fn establishConnectorAutoCommitOff<'env>(
        env: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOff>, DiagnosticRecord> {
        let mut result = DiagnosticRecord::empty();

        let mut counter: u16 = 0;
        let maxLoop;
        maxLoop = config.max_connection_trials;

        loop {
            let connectionResult = fetchOdbcConnection(env, config);
            if let Ok(res) = connectionResult {
                return Ok(res.disable_autocommit().unwrap());
            }

            counter += 1;
            if counter >= maxLoop {
                break;
            }

            result = connectionResult.err().unwrap();

            std::thread::sleep(Duration::from_millis(3000));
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
        let _data = s.inner.lock().unwrap();
        let result = LoadData::<T, AC>(sql, params, connector);

        result
    }

    pub(crate) fn execute(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &mut Connection<'_, AutocommitOff>,
    ) -> anyhow::Result<ExecuteResult, Box<dyn Error>> {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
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
        let data = s.inner.lock().unwrap();
        data.connected
    }

    fn fetchOdbcConnection<'env>(
        env: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
        let s = getInstance();
        let mut data = s.inner.lock().unwrap();

        data.connected = false;
        let connectionResult = data.establish_connection(env, config);
        data.connected = connectionResult.is_ok();

        connectionResult
    }
}
