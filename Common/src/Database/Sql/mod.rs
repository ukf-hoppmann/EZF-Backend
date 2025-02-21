pub mod Config;
pub mod Connector;
pub mod Engine;

/// Singelton for the Configuration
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
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    use diesel::result::Error;
    use diesel::{ConnectionError, MysqlConnection};

    use super::Connector::DbConnection;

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

    pub fn establishConnector() -> anyhow::Result<*mut MysqlConnection, ConnectionError> {
        let mut counter: u16 = 0;
        let maxLoop;
        let mut err = Err(ConnectionError::CouldntSetupConfiguration(Error::NotFound));

        let result = super::ConfigFactory::get();
        if let Ok(config) = result {
            maxLoop = config.max_connection_trials;
            loop {
                let result = fetchMysqlConnection();
                let s = getInstance();
                let data = s.inner.lock().unwrap();
                if result && data.connector.is_some() {
                    let connectionResult = data.connector.as_ref().unwrap();
                    if connectionResult.is_ok() && data.connected {
                        let connector = connectionResult.as_ref().unwrap() as *const MysqlConnection
                            as *mut MysqlConnection;
                        return Ok(connector);
                    } else {
                        err = Err(ConnectionError::BadConnection(
                            connectionResult
                                .as_ref()
                                .err()
                                .as_ref()
                                .unwrap()
                                .to_string(),
                        ));
                    }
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

        let err;

        if data.connected {
            let _ = data.connector.as_ref().unwrap().as_ref().unwrap();
            data.connected = false;
            return Ok(());
        } else {
            err = data
                .connector
                .as_ref()
                .unwrap()
                .as_ref()
                .err()
                .unwrap()
                .to_string();
        }

        Err(err)
    }

    /// Getter-function for the database connection to read it from all over the code by calling the singelton
    ///
    /// # Return
    ///
    /// * `connection` - as a MysqlConnection
    //    fn fetchMysqlConnection() -> anyhow::Result<MysqlConnection, String> {
    fn fetchMysqlConnection() -> bool {
        let s = getInstance();
        let mut data = s.inner.lock().unwrap();

        let connectionResult = data.establish_connection();

        data.connected = connectionResult.is_ok();
        if data.connected {
            data.connector = Some(Ok(connectionResult.unwrap()));
        } else {
            data.connector = Some(Err(connectionResult.err().unwrap()));
        }

        data.connected
    }
}
