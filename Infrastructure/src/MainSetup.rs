/// Imports the `getHomeDir` and `to_static_str` functions from the `Common::Helper::Functions` module.
///
/// - `getHomeDir`: Retrieves the path to the user's home directory.
/// - `to_static_str`: Converts a value to a static string slice.
use Common::Helper::Functions::{getHomeDir, to_static_str};
use Entities::{
    Data::ConfigCore::ConfigCore, Interfaces::KindOfDataType,
    Repositories::ConfigRepository::ConfigRepository,
};

pub fn prepareStartup() -> Result<(), std::io::Error> {
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::GetMainConfig.to_string(),
        &format!("deployment/{}", crate::Datasource::PLUGIN_CONFIGFILE),
    );

    let mut result = false;
    let mut loglevel = Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL.to_string();

    let response =
        UseCases::ApplyPatientManager(Some(getHomeDir()), &protocol, crate::BuildOperationHandler)?;
    let repositoryRef = response.getRepository();
    if let Some(repository) = repositoryRef.downcast_ref::<ConfigRepository>() {
        for setting in repository.settingsMap.iter() {
            match setting.0 {
                KindOfDataType::ConfigCore => {
                    if let Some(configCore) = setting.1.downcast_ref::<ConfigCore>() {
                        result = !configCore.mainConfig.function_modules.is_empty();
                        if result {
                            loglevel = configCore.mainConfig.loglevel.clone();
                            MainConfigFactory::createInstance(&configCore.mainConfig);
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
    }

    result = result && Entities::registerLogger(to_static_str(loglevel));

    if result {
        Ok(())
    } else {
        Err(std::io::Error::from(std::io::ErrorKind::Other).into())
    }
}

pub mod MainConfigFactory {
    use std::sync::{Mutex, OnceLock};
    use Entities::Data::ConfigCore::MainConfig;

    struct SingletonReader {
        inner: Mutex<MainConfig>,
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
    fn getInstance(config: Option<&MainConfig>) -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(config.unwrap().clone()),
        })
    }

    pub fn createInstance(config: &MainConfig) {
        getInstance(Some(config));
    }

    pub fn getConfig() -> MainConfig {
        let s = getInstance(None);
        let data = s.inner.lock().unwrap();

        data.clone()
    }
}
