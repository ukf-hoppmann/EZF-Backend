/// MSSQL infrastructure API.
///
/// The module keeps the MSSQL connection pool lifecycle in `Connector` and the
/// SQL query construction/execution internals in `Engine`. Callers use this module
/// for connector lifecycle and database execution; the former worker facade is gone.
/// Connection pooling remains process-local and is reused across requests.
pub mod Config;
pub mod Engine;
pub(crate) mod Connector;

use welds::WeldsError;
use welds_connections::Error;
#[cfg(feature = "db_mssql")]
use welds_connections::mssql::MssqlClient;

pub trait SequentiallyData<T>: Sized {
    type Error;
    fn try_from(row: &T) -> anyhow::Result<Self, Self::Error>;
    fn from(err: Error) -> WeldsError {
        WeldsError::Database(err)
    }
}

#[cfg(feature = "db_mssql")]
pub fn establish_connector(
    config: &crate::Database::MsSql::Config::MsSqlConfig::Config
) -> anyhow::Result<MssqlClient, welds_connections::Error> {
    Connector::establish_connector(config)
}

#[cfg(feature = "db_mssql")]
pub fn remove_connector() -> anyhow::Result<(), String> {
    Connector::remove_connector()
}

#[cfg(feature = "db_mssql")]
pub fn is_connected() -> bool {
    Connector::is_connected()
}
