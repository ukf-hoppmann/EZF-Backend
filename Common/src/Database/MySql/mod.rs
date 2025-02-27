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

    /// Getter-Function for the configuration to read it from all over the code.
    ///
    /// # Return
    ///
    /// * `data_config` - as type Config
    pub fn get() -> Result<Config, String> {
        let s = getInstance(None, &String::default());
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
    use sqlx::prelude::FromRow;
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;
    use welds_connections::mysql::MysqlClient;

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

    pub fn establishConnector() -> anyhow::Result<MysqlClient, welds_connections::Error> {
        let mut counter: u16 = 0;
        let maxLoop;
        let mut err = Err(welds_connections::Error::InvalidDatabaseUrl);

        let result = super::ConfigFactory::get();
        if let Ok(config) = result {
            maxLoop = config.max_connection_trials;
            loop {
                let result = async_std::task::block_on(async {
                    let result = fetchMysqlConnection().await;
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
    /// * `connector` - as a MysqlConnection
    pub fn fetchData<T>(
        resourceOption: Option<&String>,
        sqlWhereclauseOption: Option<&String>,
        sqlLimitOption: Option<&String>,
        connector: &mut MysqlClient,
    ) -> anyhow::Result<Vec<T>, welds_connections::Error>
    where
        T: for<'r> FromRow<'r, sqlx::mysql::MySqlRow> + Unpin + Send + Sync,
    {
        let s = getInstance();
        let _data = s.inner.lock().unwrap();
        let result = async_std::task::block_on(async {
            let result = super::Engine::QueryFactory::LoadData::<T>(
                resourceOption,
                sqlWhereclauseOption,
                sqlLimitOption,
                connector,
            )
            .await;
            result
        });

        result
    }

    /// Getter-function for the database connection to read it from all over the code by calling the singelton
    ///
    /// # Return
    ///
    /// * `connection` - as a MysqlConnection
    async fn fetchMysqlConnection() -> anyhow::Result<MysqlClient, String> {
        let s = getInstance();
        let mut data = s.inner.lock().unwrap();

        let connectionResult = data.establish_connection().await;
        data.connected = connectionResult.is_ok();

        if data.connected {
            return Ok(connectionResult.unwrap());
        } else {
            return Err(connectionResult.err().unwrap().to_string());
        }
    }
}
