#[allow(non_snake_case)]
/// Prepares the application startup sequence by loading the main configuration,
/// validating required settings, initializing the global main configuration instance,
/// and registering the logger.
///
/// # Returns
///
/// Returns `Ok(())` when configuration loading and logger registration succeed.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if:
/// - the main configuration cannot be found,
/// - no function modules are configured,
/// - or logger registration fails.

/// Backward-compatible alias for [`prepare_startup`].
///
/// # Returns
///
/// Returns the same result as [`prepare_startup`].

/// Searches the repository for a [`ConfigCore`] entry.
///
/// # Parameters
///
/// - `repository`: The configuration repository to inspect.
///
/// # Returns
///
/// Returns `Some(&ConfigCore)` if a matching configuration entry is present,
/// otherwise returns `None`.

/// Utilities for storing and retrieving the process-wide main configuration instance.
///
/// This module keeps a single global [`MainConfig`] using [`std::sync::OnceLock`],
/// allowing configuration to be initialized once and accessed later.

/// Initializes the global main configuration instance.
///
/// If an instance has already been created, subsequent calls are ignored.
///
/// # Parameters
///
/// - `config`: The main configuration to store globally.

/// Attempts to retrieve the global main configuration instance.
///
/// # Returns
///
/// Returns `Some(MainConfig)` if the configuration has been initialized,
/// otherwise returns `None`.

/// Retrieves the global main configuration instance.
///
/// # Returns
///
/// Returns the stored configuration if it has been initialized.
/// If not, returns a default [`MainConfig`] value.

/// Backward-compatible alias for [`create_instance`].

/// Backward-compatible alias for [`get_config`].
use Common::Helper::Functions::getHomeDir;
use Entities::{
    Data::ConfigCore::ConfigCore,
    Interfaces::KindOfDataType,
    Repositories::ConfigRepository::ConfigRepository,
};
use std::io::{ self, ErrorKind };

pub fn prepare_startup() -> Result<(), io::Error> {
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

    let config_core = response
        .hasRepository()
        .then(|| response.getRepository())
        .and_then(|repository| repository.downcast_ref::<ConfigRepository>())
        .and_then(find_config_core)
        .ok_or_else(||
            io::Error::new(ErrorKind::InvalidData, "correct main configuration is missing")
        )?;

    if config_core.mainConfig.function_modules.is_empty() {
        return Err(io::Error::new(ErrorKind::InvalidData, "no function modules configured"));
    }

    let loglevel = config_core.mainConfig.loglevel.clone();
    MainConfigFactory::create_instance(&config_core.mainConfig);

    if Entities::registerLogger(&loglevel) {
        Ok(())
    } else {
        Err(io::Error::new(ErrorKind::Other, "logger registration failed"))
    }
}

pub fn prepareStartup() -> Result<(), io::Error> {
    prepare_startup()
}

fn find_config_core(repository: &ConfigRepository) -> Option<&ConfigCore> {
    repository.settingsMap.iter().find_map(|(kind, value)| {
        match kind {
            KindOfDataType::ConfigCore => value.downcast_ref::<ConfigCore>(),
            _ => None,
        }
    })
}

pub mod MainConfigFactory {
    use std::sync::OnceLock;
    use Entities::Data::ConfigCore::MainConfig;

    static INSTANCE: OnceLock<MainConfig> = OnceLock::new();

    pub fn create_instance(config: &MainConfig) {
        let _ = INSTANCE.set(config.clone());
    }

    pub fn try_get_config() -> Option<MainConfig> {
        INSTANCE.get().cloned()
    }

    pub fn get_config() -> MainConfig {
        try_get_config().unwrap_or_default()
    }

    pub fn createInstance(config: &MainConfig) {
        create_instance(config);
    }

    pub fn getConfig() -> MainConfig {
        get_config()
    }
}
