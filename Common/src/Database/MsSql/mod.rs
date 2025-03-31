pub mod Config;
pub mod Connector;
pub mod Engine;

pub mod ConfigFactory {
    use super::Config::Config;
    use std::sync::{Mutex, OnceLock};

    struct SingletonReader {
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
    pub fn create(path: &str, json: &str) -> Result<Config, String> {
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

pub mod ConnectionFactory {
    use super::Connector::DbConnection;
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;
    use welds::state::DbState;
    use welds::{Client, Row, TransactStart, WeldsError};
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;

    /*
     * This struct represents the singleton reader
     */
    struct SingletonReader {
        /*
         * This field represents the inner
         */
        inner: Mutex<DbConnection>,
    }

    /*
     * This function returns the instance
     */
    fn getInstance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(DbConnection::default()),
        })
    }

    pub fn establishConnector(
        config: &super::Config::Config,
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        let mut counter: u16 = 0;
        let maxLoop;
        let mut err = Err(welds_connections::Error::InvalidDatabaseUrl);

        maxLoop = config.max_connection_trials;

        loop {
            let result = async_std::task::block_on(async {
                let result = fetchMssqlConnection(config).await;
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

    pub fn removeConnector() -> anyhow::Result<(), String> {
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
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = async_std::task::block_on(async {
            let result = super::Engine::QueryFactory::LoadData::<T>(sql, params, connector).await;
            result
        });

        result
    }

    /// Getter-function for database fetch data asynchronous
    ///
    /// # Return
    ///
    /// * `connector` - as a MssqlConnection
    pub async fn fetchDataAsync<T>(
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
        let result = super::Engine::QueryFactory::LoadData::<T>(sql, params, connector).await;
        result
    }

    /// Execute function for database include transaction mechanism
    ///
    /// # Return
    ///
    /// * `connector` - as a MssqlConnection
    pub fn execute(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient,
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;
            let result = super::Engine::QueryFactory::Execute(sql, params, &transaction).await;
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
    pub async fn executeAsync(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client,
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = super::Engine::QueryFactory::Execute(sql, params, connector).await;
        result
    }

    /// Getter-function for the database connection to read it from all over the code by calling the singelton
    ///
    /// # Return
    ///
    /// * `connection` - as a MssqlConnection
    async fn fetchMssqlConnection(
        config: &super::Config::Config,
    ) -> anyhow::Result<MssqlClient, String> {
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
