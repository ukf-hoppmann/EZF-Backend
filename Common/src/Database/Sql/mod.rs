pub mod Connector;
pub mod Setup;

/// Singelton for the Configuration
pub mod ConfigFactory {
    use std::{
        path::PathBuf,
        sync::{Mutex, OnceLock},
    };

    use super::Setup::Config;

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
                    .read_config(contents.to_string())
                    .unwrap()
                    .build(appdir),
            ),
        })
    }

    pub fn setup(configfile: &str) -> Result<String, String> {
        let result = crate::Helper::Functions::readfiletostring(configfile);
        let errmsg;

        if let Ok(json) = result.as_ref() {
            let path = PathBuf::from(configfile.to_string())
                .parent()
                .unwrap()
                .to_string_lossy()
                .to_string();
            let result = init(Some(&path), json);
            if let Ok(config) = result.as_ref() {
                let substitute = serde_json::to_string(config);
                if let Ok(ser) = substitute {
                    return Ok(ser);
                } else {
                    errmsg = substitute.err().unwrap().to_string();
                }
            } else {
                errmsg = result.err().unwrap().to_string();
            }
        } else {
            errmsg = result.err().unwrap().to_string();
        }

        Err(errmsg)
    }

    /// Function to call the SingeltonReader and initialze the configuration file. Function that is called in the main as a command line argument
    ///
    /// # Argument
    ///
    /// * `contents`  - as `String` that is the content of the configuraion-file
    ///
    /// # Return
    ///
    /// * `Ok(singelton_for_config)` - if reading file is ok
    /// * `Err("Failed to initialize it")`- if reading file is not ok
    pub fn init(appdir: Option<&str>, contents: &str) -> Result<Config, String> {
        let s = getInstance(appdir, contents);
        if s.inner.lock().is_ok() {
            let config = s.inner.lock().unwrap().to_owned();
            return Ok(config);
        } else {
            Err("Failed to initialize configuration".to_string())
        }
    }

    /// Getter-Function for the configuration to read it from all over the code.
    ///
    /// # Return
    ///
    /// * `data_config` - as type Config
    pub fn get() -> Config {
        let s = getInstance(None, "");
        let data_config = s.inner.lock().unwrap().to_owned();

        data_config
    }
}

pub mod ConnectionFactory {
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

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

    pub fn establishConnector() -> anyhow::Result<(), String> {
        let mut counter: u16 = 0;

        let MAX_CONNECTION_LOOP: u16 = super::ConfigFactory::get().max_connection_trials;
        let mut resultstr;

        loop {
            let connectionResult = fetchMysqlConnection();
            if connectionResult.is_ok() {
                return Ok(());
            } else {
                resultstr = connectionResult.err().unwrap().to_string();
            }

            counter += 1;
            if counter >= MAX_CONNECTION_LOOP {
                break;
            }

            std::thread::sleep(Duration::from_millis(3000));
        }

        Err(resultstr)
    }

    pub fn removeConnector() -> anyhow::Result<(), String> {
        let s = getInstance();
        let mut data = s.inner.lock().unwrap();

        if data.connector.is_some() {
            data.connector = None;
            data.connected = false;
            return Ok(());
        }

        Err("Database connector has already been removed.".to_string())
    }

    /// Getter-function for the database connection to read it from all over the code by calling the singelton
    ///
    /// # Return
    ///
    /// * `connection` - as a MysqlConnection
    fn fetchMysqlConnection() -> anyhow::Result<(), String> {
        let s = getInstance();
        let mut data = s.inner.lock().unwrap();

        let result: anyhow::Result<(), String>;

        let connectionResult = data.establish_connection();
        data.connected = connectionResult.is_ok();

        if data.connected {
            data.connector = Some(Ok(connectionResult.unwrap()));
            result = Ok(());
        } else {
            let errStr = connectionResult.err().unwrap().to_string();
            result = Err(errStr);
        }

        result
    }
}
