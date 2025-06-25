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
    use crate::Database::Odbc::Engine::OdbcQueryFacotry::LoadData;
    use crate::Database::Odbc::OdbcSupportedType;
    use odbc::safe::AutocommitMode;
    use odbc::safe::AutocommitOn;
    use odbc::{Connection, DiagnosticRecord, Environment, OdbcType, Version3};
    use std::error::Error;
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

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

    pub fn establishConnector<'env>(
        env: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
        let mut result;

        let mut counter: u16 = 0;
        let maxLoop;
        maxLoop = config.max_connection_trials;

        loop {
            result = async_std::task::block_on(async {
                let result = fetchOdbcConnection(env, config).await?;
                Ok(result)
            });

            let s = getInstance();
            let data = s.inner.lock().unwrap();

            if result.is_ok() {
                if data.connected {
                    return result;
                }
            }

            counter += 1;
            if counter >= maxLoop {
                break;
            }

            std::thread::sleep(Duration::from_millis(3000));
        }

        result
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

    async fn fetchOdbcConnection<'env>(
        env: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
        let s = getInstance();
        let mut data = s.inner.lock().unwrap();

        data.connected = false;
        let connectionResult = data.establish_connection(env, config).await?;
        data.connected = true;

        Ok(connectionResult)
    }

    pub(crate) fn isConnected() -> bool {
        let s = getInstance();
        let data = s.inner.lock().unwrap();
        data.connected
    }
}
