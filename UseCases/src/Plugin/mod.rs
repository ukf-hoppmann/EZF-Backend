//! Factory and singleton access layer for runtime plugin management.
//!
//! This module provides a thread-safe, process-wide entry point to load, query,
//! execute, and unload plugins through an internal `PluginManager` guarded by
//! `Mutex` + `OnceLock`.
//!
//! # Responsibilities
//!
//! - Lazily initialize a single `PluginManager` instance.
//! - Load one plugin file or scan/load many plugin files from a directory pattern.
//! - Check whether a plugin is already loaded (by plugin runtime name).
//! - Resolve plugin IDs by name.
//! - Execute plugin operations (`apply_plugin`) and endpoint requests (`handle_endpoint`).
//! - Broadcast sanitized backend-session lifecycle events to loaded plugins.
//! - Expose inspection helpers (loaded names/ids, count, catalog, `has_plugins`).
//! - Unload a single plugin or all plugins.
//!
//! # Error model
//!
//! Plugin loading/unloading uses `PluginManagerError`, which captures:
//!
//! - catalog validation errors,
//! - invalid paths and glob patterns,
//! - dynamic library / constructor symbol loading failures,
//! - runtime/manifest name mismatches,
//! - initialization failures,
//! - already-loaded / not-found / unload failures.
//!
//! `PluginManagerError` implements `Display` and `std::error::Error`, forwarding
//! nested sources where available.
//!
//! Endpoint execution maps loading/lookup failures to `PluginEndpointError` with
//! stable error codes/messages suitable for API responses.
//!
//! # Concurrency notes
//!
//! All public operations synchronize on a global mutex. Calls are serialized to
//! guarantee manager consistency. Session lifecycle callbacks are also invoked
//! under this lock and therefore must not re-enter the plugin factory.
//!
//! # Behavior notes
//!
//! - `load_plugin_if_missing` attempts lazy loading from the plugin root path.
//! - Name-based lookup is the canonical way to select a plugin at runtime.
//! - `with_plugin_by_name` and `with_all_plugins` provide scoped mutable access
//!   to plugin instances via closures.
//! - `apply_plugin` builds protocol, runs domain setup, and applies the domain.
//!
//! # Return conventions
//!
//! - `is_plugin_loaded` / `load_plugin_if_missing`: `Ok(true)` when plugin is
//!   available after optional lazy loading.
//! - `with_*` helpers: `None` when no matching plugin (or no plugins) is present.
//! - bulk load/unload functions return counts of affected plugins.
pub mod ApiContract;
pub(crate) mod PluginManager;
pub mod Factory {
    use super::PluginManager::{ PluginManager };
    use crate::{
        Interfaces::{ IOperation::IOperation, IPlugin::IPlugin, IResponse::IResponse },
        Plugin::ApiContract::{
            PluginCatalog,
            PluginCatalogError,
            PluginEndpointError,
            PluginEndpointRequest,
            PluginEndpointResponse,
            PluginLifecycleError,
            PluginSessionContext,
        },
        Protocol::Builder::Protocol,
    };
    use Common::Helper::Functions::getPluginRootDir;
    use Entities::Interfaces::KindOfDataAccessType;
    use glob::PatternError;
    use std::{
        io::{ Error, ErrorKind },
        panic::{ AssertUnwindSafe, catch_unwind },
        path::{ Path, PathBuf },
        sync::{ Mutex, OnceLock },
    };

    pub type BuildOperationHandling = fn(Option<&str>, &Protocol) -> Box<dyn IOperation>;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PluginSessionNotificationFailure {
        pub plugin_name: String,
        pub error: PluginLifecycleError,
    }

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct PluginSessionNotificationReport {
        pub notified_plugins: Vec<String>,
        pub failures: Vec<PluginSessionNotificationFailure>,
    }

    impl PluginSessionNotificationReport {
        pub fn is_success(&self) -> bool {
            self.failures.is_empty()
        }
    }

    #[derive(Debug)]
    pub enum PluginManagerError {
        InvalidCatalog(PluginCatalogError),
        InvalidPluginPath(PathBuf),
        InvalidGlobPattern {
            pattern: String,
            source: PatternError,
        },
        RoutePreparation(String),
        LibraryLoad {
            path: PathBuf,
            source: libloading::Error,
        },
        ConstructorLoad {
            path: PathBuf,
            symbol: &'static str,
            source: libloading::Error,
        },
        PluginNameMismatch {
            path: PathBuf,
            runtime_name: String,
            manifest_name: String,
        },
        PluginInitializationFailed {
            path: PathBuf,
        },
        PluginAlreadyLoaded {
            path: PathBuf,
            id: i64,
        },
        PluginNotFound {
            id: i64,
        },
        PluginUnloadFailed {
            id: i64,
        },
    }

    impl std::fmt::Display for PluginManagerError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                PluginManagerError::InvalidCatalog(error) =>
                    write!(f, "Invalid catalog configuration: {:?}", error),
                PluginManagerError::InvalidPluginPath(path) =>
                    write!(f, "Invalid plugin path: {:?}", path),
                PluginManagerError::InvalidGlobPattern { pattern, source } =>
                    write!(f, "Invalid glob pattern '{}': {}", pattern, source),
                PluginManagerError::RoutePreparation(error) =>
                    write!(f, "Failed to prepare routes for plugin: {}", error),
                PluginManagerError::LibraryLoad { path, source } =>
                    write!(f, "Failed to load library at {:?}: {}", path, source),
                PluginManagerError::ConstructorLoad { path, symbol, source } =>
                    write!(f, "Failed to load constructor '{}' at {:?}: {}", symbol, path, source),
                PluginManagerError::PluginNameMismatch { path, runtime_name, manifest_name } =>
                    write!(
                        f,
                        "Failed to match plugin '{:?}' , {:?} : {}",
                        path,
                        runtime_name,
                        manifest_name
                    ),
                PluginManagerError::PluginInitializationFailed { path } =>
                    write!(f, "Plugin initialization failed at {:?}", path),
                PluginManagerError::PluginAlreadyLoaded { path, id } =>
                    write!(f, "Plugin already loaded at {:?} with id {}", path, id),
                PluginManagerError::PluginNotFound { id } =>
                    write!(f, "Plugin not found with id {}", id),
                PluginManagerError::PluginUnloadFailed { id } =>
                    write!(f, "Failed to unload plugin with id {}", id),
            }
        }
    }

    impl std::error::Error for PluginManagerError {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            match self {
                PluginManagerError::InvalidGlobPattern { source, .. } => Some(source),
                PluginManagerError::LibraryLoad { source, .. } => Some(source),
                PluginManagerError::ConstructorLoad { source, .. } => Some(source),
                _ => None,
            }
        }
    }

    struct SingletonReader {
        inner: Mutex<PluginManager>,
    }

    fn instance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(PluginManager::new()),
        })
    }

    #[allow(unused)]
    pub(crate) fn unload_plugin(id: i64) -> Result<(), PluginManagerError> {
        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();
        manager.unload_plugin(id)
    }

    pub(crate) fn unload_plugins() -> Result<usize, PluginManagerError> {
        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();
        let report = manager.unload_plugins()?;
        Ok(report.unloaded_count())
    }

    pub(crate) fn is_plugin_loaded(
        plugin_name: &str,
        plugin_path: &str
    ) -> Result<bool, PluginManagerError> {
        if find_id_by_name(plugin_name).is_some() {
            return Ok(true);
        }

        let len = load_plugins(plugin_path)?;
        Ok(len > 0 && find_id_by_name(plugin_name).is_some())
    }

    pub(crate) fn find_id_by_name(plugin_name: &str) -> Option<i64> {
        let singleton = instance();
        let manager = singleton.inner.lock().unwrap();

        manager
            .plugin_ids()
            .into_iter()
            .find(|id| manager.get_plugin(*id).is_some_and(|plugin| plugin.name() == plugin_name))
    }

    pub fn load_plugin_file(path: &Path) -> Result<i64, PluginManagerError> {
        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();
        manager.load_plugin_file(path)
    }

    pub fn load_plugins(plugin_path: &str) -> Result<usize, PluginManagerError> {
        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();
        let report = manager.load_plugins(plugin_path)?;
        Ok(report.loaded_count())
    }

    pub fn database_domain_setup(
        path: Option<&str>,
        protocol: &Protocol,
        database: &mut String,
        operation: &mut Option<Box<dyn IOperation>>,
        callback: &BuildOperationHandling
    ) {
        if protocol.accesstype == KindOfDataAccessType::DATABASE {
            let paramsRef = protocol.params.split_once('|');
            if let Some(params) = paramsRef {
                *database = params.0.into();

                let plugin_dir = crate
                    ::GetPluginDatabaseConfigPath(database)
                    .to_string_lossy()
                    .to_string();

                let _ = crate::Plugin::Factory
                    ::load_plugin_if_missing(database, &plugin_dir)
                    .is_ok();

                let _ = crate::Plugin::Factory::with_plugin_by_name(database, |plugin| {
                    if plugin.isLoaded() {
                        let mut protocol = protocol.clone();
                        protocol.params = params.1.to_string();
                        plugin.domainSetup(None, &protocol);
                    }
                });
            }
        } else {
            let op = callback(path, protocol);
            *operation = Some(op);
        }
    }

    pub fn load_plugin_if_missing(
        plugin_name: &str,
        plugin_path: &str
    ) -> Result<bool, PluginManagerError> {
        is_plugin_loaded(plugin_name, plugin_path)
    }

    pub fn with_plugin_by_name<R, F>(plugin_name: &str, func: F) -> Option<R>
        where F: FnOnce(&mut dyn IPlugin) -> R
    {
        if plugin_name.is_empty() {
            return None;
        }

        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();

        let id = manager
            .plugin_ids()
            .into_iter()
            .find(|id| manager.get_plugin(*id).is_some_and(|plugin| plugin.name() == plugin_name))?;

        let plugin = manager.get_plugin_mut(id)?;
        Some(func(plugin))
    }

    pub fn plugin_catalog() -> PluginCatalog {
        let singleton = instance();
        let manager = singleton.inner.lock().unwrap();

        let catalog = manager.catalog();
        catalog
    }

    pub fn with_all_plugins<R, F>(func: F) -> Option<Vec<R>> where F: Fn(&mut dyn IPlugin) -> R {
        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();

        let ids = manager.plugin_ids();
        if ids.is_empty() {
            return None;
        }

        let mut results = Vec::with_capacity(ids.len());

        for id in ids {
            if let Some(plugin) = manager.get_plugin_mut(id) {
                results.push(func(plugin));
            }
        }

        Some(results)
    }

    pub fn notify_session_closed(
        context: &PluginSessionContext
    ) -> PluginSessionNotificationReport {
        let singleton = instance();
        let mut manager = match singleton.inner.lock() {
            Ok(manager) => manager,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut report = PluginSessionNotificationReport::default();

        for id in manager.plugin_ids() {
            let Some(plugin) = manager.get_plugin_mut(id) else {
                continue;
            };

            let plugin_name = plugin.name();
            report.notified_plugins.push(plugin_name.clone());

            let notification = catch_unwind(AssertUnwindSafe(|| plugin.on_session_closed(context)));

            match notification {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    report.failures.push(PluginSessionNotificationFailure {
                        plugin_name,
                        error,
                    });
                }
                Err(_) => {
                    report.failures.push(PluginSessionNotificationFailure {
                        plugin_name,
                        error: PluginLifecycleError::new(
                            "plugin_session_callback_panicked",
                            "The plugin panicked while processing a closed session"
                        ),
                    });
                }
            }
        }

        report
    }

    pub fn apply_plugin_request_scoped(
        user: &str,
        plugin_name: &str,
        path: Option<&str>,
        function: &str,
        params: &str
    ) -> anyhow::Result<Box<dyn IResponse>> {
        if !load_plugin_if_missing(plugin_name, &getPluginRootDir()).map_err(anyhow::Error::from)? {
            return Err(Error::from(ErrorKind::NotFound).into());
        }

        let mut plugin = with_plugin_by_name(plugin_name, |plugin| plugin.to_box()).ok_or_else(||
            Error::from(ErrorKind::NotFound)
        )?;

        let protocol = plugin.buildProtocol(function, params);
        plugin.domainSetup(path, &protocol);
        plugin.getDomain().apply(user)
    }

    pub fn apply_plugin(
        user: &str,
        plugin_name: &str,
        path: Option<&str>,
        function: &str,
        params: &str
    ) -> anyhow::Result<Box<dyn IResponse>> {
        if !load_plugin_if_missing(plugin_name, &getPluginRootDir()).map_err(anyhow::Error::from)? {
            return Err(Error::from(ErrorKind::NotFound).into());
        }

        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();

        let id = manager
            .plugin_ids()
            .into_iter()
            .find(|id| manager.get_plugin(*id).is_some_and(|plugin| plugin.name() == plugin_name))
            .ok_or_else(|| Error::from(ErrorKind::NotFound))?;

        let plugin = manager.get_plugin_mut(id).ok_or_else(|| Error::from(ErrorKind::NotFound))?;

        let protocol = plugin.buildProtocol(function, params);
        plugin.domainSetup(path, &protocol);
        let response = plugin.getDomain().apply(user)?;

        Ok(response)
    }

    pub fn loaded_plugin_names() -> Vec<String> {
        let singleton = instance();
        let manager = singleton.inner.lock().unwrap();

        manager
            .plugin_ids()
            .into_iter()
            .filter_map(|id| manager.get_plugin(id).map(|plugin| plugin.name().to_string()))
            .collect()
    }

    pub fn loaded_plugin_ids() -> Vec<i64> {
        let singleton = instance();
        let manager = singleton.inner.lock().unwrap();
        manager.plugin_ids()
    }

    pub fn plugin_count() -> usize {
        let singleton = instance();
        let manager = singleton.inner.lock().unwrap();
        manager.plugin_count()
    }

    pub fn has_plugins() -> bool {
        plugin_count() > 0
    }

    pub fn handle_endpoint(
        plugin_name: &str,
        request: PluginEndpointRequest
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        if
            !load_plugin_if_missing(plugin_name, &getPluginRootDir()).map_err(|error| {
                PluginEndpointError::internal(
                    "plugin_load_failed",
                    "Failed to load the specified plugin",
                    &format!("Failed to load plugin '{}': {}", plugin_name, error)
                )
            })?
        {
            return Err(
                PluginEndpointError::not_found(
                    "plugin_not_found",
                    "The specified plugin could not be found",
                    &format!("Plugin '{}' is not available in the system", plugin_name)
                )
            );
        }

        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();

        let id = manager
            .plugin_ids()
            .into_iter()
            .find(|id| manager.get_plugin(*id).is_some_and(|plugin| plugin.name() == plugin_name))
            .ok_or_else(||
                PluginEndpointError::not_found(
                    "plugin_not_found",
                    "The specified plugin could not be found",
                    &format!("Plugin '{}' is not available in the system", plugin_name)
                )
            )?;

        let plugin = manager
            .get_plugin_mut(id)
            .ok_or_else(||
                PluginEndpointError::not_found(
                    "plugin_not_found",
                    "The specified plugin could not be found",
                    &format!("Plugin '{}' is not available in the system", plugin_name)
                )
            )?;

        plugin.handle_endpoint(request)
    }
}
