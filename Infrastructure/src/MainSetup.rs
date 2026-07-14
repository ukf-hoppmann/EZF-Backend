/// Prepares the application for startup by loading and validating the configuration.
///
/// This function performs the following operations:
/// 1. Retrieves the main configuration from the deployment configuration file
/// 2. Validates that function modules are configured
/// 3. Extracts the log level from the configuration
/// 4. Initializes the main configuration factory as a singleton
/// 5. Registers the logger with the configured log level
///
/// # Returns
///
/// Returns `Ok(())` if the startup preparation is successful, including:
/// - Successfully loading the configuration repository
/// - Finding a valid `ConfigCore` with non-empty function modules
/// - Successfully registering the logger
///
/// Returns `Err(std::io::Error)` if:
/// - The configuration repository cannot be loaded
/// - No function modules are configured
/// - Logger registration fails
///
/// # Errors
///
/// This function will propagate errors from `UseCases::ApplyPatientManager` and
/// may return an `std::io::Error` with `ErrorKind::Other` if validation fails.
use Common::Helper::Functions::getHomeDir;
use Entities::{
    Data::ConfigCore::ConfigCore,
    Interfaces::KindOfDataType,
    Repositories::ConfigRepository::ConfigRepository,
};

pub fn prepareStartup() -> Result<(), std::io::Error> {
    let mut result = false;

    let mut loglevel = Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL.to_string();
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &UseCases::Protocol::GeneralFuncton::GetMainConfig.to_string(),
        &format!("deployment/{}", crate::Datasource::PLUGIN_CONFIGFILE)
    );

    let response = UseCases::ApplyPatientManager(
        "",
        "",
        Some(getHomeDir()),
        &protocol,
        crate::BuildOperationHandler
    )?;
    if response.hasRepository() {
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
    }

    result = result && Entities::registerLogger(&loglevel);

    if result {
        Ok(())
    } else {
        Err(std::io::Error::from(std::io::ErrorKind::Other).into())
    }
}

pub mod MainConfigFactory {
    use std::sync::{ Mutex, OnceLock };
    use Entities::Data::ConfigCore::MainConfig;

    struct SingletonReader {
        inner: Mutex<MainConfig>,
    }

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
