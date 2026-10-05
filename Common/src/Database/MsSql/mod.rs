/// MSSQL infrastructure API.
///
/// The module keeps the MSSQL connection pool lifecycle in `Connector` and the
/// SQL query construction/execution internals in `Engine`. Callers use this module
/// for connector lifecycle and database execution; the former worker facade is gone.
/// Connection pooling remains process-local and is reused across requests.
pub mod Engine;

use welds::WeldsError;
use welds_connections::Error;

pub trait SequentiallyData<T>: Sized {
    type Error;
    fn try_from(row: &T) -> anyhow::Result<Self, Self::Error>;
    fn from(err: Error) -> WeldsError {
        WeldsError::Database(err)
    }
}
