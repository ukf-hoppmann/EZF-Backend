/// Prepares the application startup sequence by loading the main configuration,
/// initializing the global main-config singleton, and registering the logger.
///
/// # What it does
/// 1. Builds a protocol for loading the main configuration file.
/// 2. Builds and executes the file operation directly through the infrastructure handler.
/// 3. Extracts a `ConfigRepository` from the response.
/// 4. Searches the repository for `KindOfDataType::ConfigCore`.
/// 5. Stores `mainConfig` in `MainConfigFactory`.
/// 6. Registers logging using the configured log level.
///
/// # Errors
/// Returns `std::io::Error` if:
/// - the use-case pipeline fails,
/// - no repository is present or it is not a `ConfigRepository`,
/// - a valid `ConfigCore` cannot be found,
/// - logger registration fails.
///
/// # Returns
/// - `Ok(())` when startup preparation succeeds.
/// - `Err(io::Error)` when any required startup step fails.

/// Backward-compatible camelCase alias for [`prepare_startup`].
///
/// Prefer using [`prepare_startup`] in new code.

/// Searches a [`ConfigRepository`] for the first stored [`ConfigCore`] entry.
///
/// # Returns
/// - `Some(&ConfigCore)` when a `KindOfDataType::ConfigCore` item is found and
///   can be downcast successfully.
/// - `None` otherwise.

/// Factory module for one-time global storage and access of `MainConfig`.
///
/// Uses `OnceLock<MainConfig>` to ensure configuration is initialized at most once.
/// Subsequent calls to initialize are ignored by design.

/// Initializes the global `MainConfig` instance once.
///
/// If the instance is already initialized, this call has no effect.

/// Attempts to retrieve the initialized global `MainConfig`.
///
/// # Returns
/// - `Some(MainConfig)` if initialized.
/// - `None` if not initialized yet.

/// Retrieves the global `MainConfig`, falling back to `Default` when missing.
///
/// # Returns
/// - The initialized configuration if present.
/// - `MainConfig::default()` otherwise.

/// Backward-compatible camelCase alias for [`create_instance`].
///
/// Prefer using [`create_instance`] in new code.
#[allow(non_snake_case)]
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

    // The main configuration is infrastructure data and must no longer pass
    // through the PatientManager / legacy protocol execution path.
    let mut operation = crate::BuildOperationHandler(Some(getHomeDir()), &protocol);
    let response = operation
        .apply("")
        .map_err(|error| {
            io::Error::new(ErrorKind::Other, format!("main configuration load failed: {}", error))
        })?;

    let config_core = response
        .hasRepository()
        .then(|| response.getRepository())
        .and_then(|repository| repository.downcast_ref::<ConfigRepository>())
        .and_then(find_config_core)
        .ok_or_else(||
            io::Error::new(ErrorKind::InvalidData, "correct main configuration is missing")
        )?;

    let loglevel = config_core.mainConfig.loglevel.clone();
    MainConfigFactory::create_instance(&config_core.mainConfig);

    if Entities::registerLogger(&loglevel) {
        Ok(())
    } else {
        Err(io::Error::new(ErrorKind::Other, "logger registration failed"))
    }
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
}
