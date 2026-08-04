/// Plugin factory module providing a singleton-based plugin management system.
///
/// This module manages the lifecycle of dynamically loaded plugins, including loading,
/// unloading, and accessing installed plugins. It uses a thread-safe singleton pattern
/// with `OnceLock` and `Mutex` to ensure safe concurrent access to the plugin manager.
///
/// # Overview
///
/// The factory provides a high-level API for:
/// - Loading plugins from filesystem paths and glob patterns
/// - Unloading individual or all plugins
/// - Querying plugin information and status
/// - Executing plugin operations with type-safe callbacks
/// - Applying plugin domain-specific logic with protocol builders
///
/// # Architecture
///
/// - **SingletonReader**: A thread-safe wrapper around `PluginManager` using `OnceLock` for lazy initialization
/// - **PluginManagerError**: Comprehensive error type covering all failure scenarios
/// - **Callback-based API**: Functions like `with_plugin_by_name` and `with_all_plugins` use closures
///   for safe, flexible plugin interaction without exposing internal state
///
/// # Thread Safety
///
/// All public functions acquire a mutex lock on the singleton manager. Operations are blocking
/// but guarantee thread-safe access to the underlying plugin collection.
///
/// # Error Handling
///
/// The module defines `PluginManagerError` implementing `std::error::Error` with detailed
/// variants for different failure modes including path validation, library loading,
/// constructor resolution, and plugin lifecycle issues.
///
/// # Examples
///
/// Load a plugin if not already loaded:
/// ```ignore
/// let loaded = load_plugin_if_missing("my_plugin", "/path/to/plugins")?;
/// ```
///
/// Execute a callback on a named plugin:
/// ```ignore
/// let result = with_plugin_by_name("my_plugin", |plugin| {
///     plugin.execute_operation()
/// });
/// ```
///
/// Apply a plugin domain operation:
/// ```ignore
/// let response = apply_plugin("user123", "plugin_name", Some("/domain/path"), "method", "params")?;
/// ```
pub(crate) mod PluginManager;

pub mod Factory {
    use super::PluginManager::{ PluginManager };
    use crate::{
        Interfaces::{ IOperation::IOperation, IPlugin::IPlugin, IResponse::IResponse },
        Protocol::Builder::Protocol,
    };
    use Common::Helper::Functions::getPluginRootDir;
    use glob::PatternError;
    use std::{ io::{ Error, ErrorKind }, path::{ Path, PathBuf }, sync::{ Mutex, OnceLock } };

    pub(crate) type BuildOperationHandling = fn(Option<&str>, &Protocol) -> Box<dyn IOperation>;

    #[derive(Debug)]
    pub enum PluginManagerError {
        InvalidPluginPath(PathBuf),
        InvalidGlobPattern {
            pattern: String,
            source: PatternError,
        },
        LibraryLoad {
            path: PathBuf,
            source: libloading::Error,
        },
        ConstructorLoad {
            path: PathBuf,
            symbol: &'static str,
            source: libloading::Error,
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
                PluginManagerError::InvalidPluginPath(path) =>
                    write!(f, "Invalid plugin path: {:?}", path),
                PluginManagerError::InvalidGlobPattern { pattern, source } =>
                    write!(f, "Invalid glob pattern '{}': {}", pattern, source),
                PluginManagerError::LibraryLoad { path, source } =>
                    write!(f, "Failed to load library at {:?}: {}", path, source),
                PluginManagerError::ConstructorLoad { path, symbol, source } =>
                    write!(f, "Failed to load constructor '{}' at {:?}: {}", symbol, path, source),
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

    pub fn find_id_by_name(plugin_name: &str) -> Option<i64> {
        let singleton = instance();
        let manager = singleton.inner.lock().unwrap();

        manager
            .plugin_ids()
            .into_iter()
            .find(|id| manager.get_plugin(*id).is_some_and(|plugin| plugin.name() == plugin_name))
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

    /// Executes a plugin on a request-scoped clone.
    ///
    /// This variant releases the plugin-manager mutex before protocol setup and
    /// domain execution. It is intended for domain plugins such as
    /// `VariantFilter` that delegate to another plugin while handling the same
    /// request. Holding the manager mutex across `apply()` would otherwise
    /// deadlock when the nested plugin is resolved.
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
}
