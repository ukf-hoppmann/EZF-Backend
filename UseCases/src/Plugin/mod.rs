//! Provides a singleton-backed plugin management facade for loading, querying,
//! invoking, and unloading dynamically loaded plugins.
//!
//! This module wraps [`PluginManager`] behind a global [`OnceLock`] + [`Mutex`],
//! exposing convenience functions for common plugin lifecycle operations.
//!
//! # Threading
//! All operations serialize access through an internal mutex.
//!
//! # Errors
//! Most fallible operations return [`PluginManagerError`] to preserve context
//! (invalid paths, glob parsing, dynamic library loading, symbol lookup, etc.).

/// Represents all plugin-manager related failures surfaced by this facade.
///
/// Variants include path validation errors, glob pattern parsing errors,
/// dynamic library loading failures, constructor symbol lookup failures,
/// and lifecycle failures such as duplicate load or failed unload.

/// Loads all plugins discoverable from `plugin_path`.
///
/// Returns the number of newly loaded plugins.
///
/// # Errors
/// Returns [`PluginManagerError`] if discovery or loading fails.

/// Unloads all currently loaded plugins.
///
/// Returns the number of successfully unloaded plugins.
///
/// # Errors
/// Returns [`PluginManagerError`] if the unload operation fails.

/// Finds a loaded plugin ID by exact plugin name.
///
/// Returns `Some(id)` if found, otherwise `None`.

/// Checks whether a plugin is loaded; if not, attempts to load plugins from `plugin_path`
/// and checks again.
///
/// Returns `true` if the named plugin is available after the check/load attempt.
///
/// # Errors
/// Returns [`PluginManagerError`] if loading fails.

/// Ensures a plugin is available by name, loading from `plugin_path` if necessary.
///
/// Returns `true` if the plugin is loaded after the operation.
///
/// # Errors
/// Returns [`PluginManagerError`] if loading fails.

/// Executes `func` with mutable access to the plugin identified by `plugin_name`.
///
/// Returns `Some(result)` if the plugin exists, otherwise `None`.
/// Returns `None` immediately when `plugin_name` is empty.

/// Executes `func` for every loaded plugin and collects all results.
///
/// Returns `Some(Vec<R>)` when at least one plugin is loaded, otherwise `None`.

/// Applies a named plugin domain operation for `user`.
///
/// This function:
/// 1. Ensures the plugin is loaded,
/// 2. Builds a protocol from `function` and `params`,
/// 3. Performs domain setup using `path`,
/// 4. Invokes the plugin domain `apply` method.
///
/// Returns the plugin response on success.
///
/// # Errors
/// Returns an error if the plugin cannot be found/loaded or if domain application fails.

/// Returns the names of all currently loaded plugins.

/// Returns the IDs of all currently loaded plugins.

/// Returns the number of currently loaded plugins.

/// Returns `true` if at least one plugin is currently loaded.

/// Loads a single plugin dynamic library file at `path`.
///
/// Returns the assigned plugin ID.
///
/// # Errors
/// Returns [`PluginManagerError`] if the file cannot be loaded.

/// Unloads the plugin identified by `id`.
///
/// # Errors
/// Returns [`PluginManagerError`] if no such plugin exists or unload fails.
pub mod PluginManager;

pub mod Factory {
    use super::PluginManager::{ PluginManager };
    use crate::{
        Interfaces::{ IOperation::IOperation, IPlugin::IPlugin, IResponse::IResponse },
        Protocol::Builder::Protocol,
    };
    use Common::Helper::Functions::getPluginRootDir;
    use glob::PatternError;
    use std::{ io::{ Error, ErrorKind }, path::{ Path, PathBuf }, sync::{ Mutex, OnceLock } };

    pub type BuildOperationHandling = fn(Option<&str>, &Protocol) -> Box<dyn IOperation>;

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

    pub fn load_plugins(plugin_path: &str) -> Result<usize, PluginManagerError> {
        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();
        let report = manager.load_plugins(plugin_path)?;
        Ok(report.loaded_count())
    }

    pub(crate) fn unload_plugins() -> Result<usize, PluginManagerError> {
        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();
        let report = manager.unload_plugins()?;
        Ok(report.unloaded_count())
    }

    pub fn find_id_by_name(plugin_name: &str) -> Option<i64> {
        let singleton = instance();
        let manager = singleton.inner.lock().unwrap();

        manager
            .plugin_ids()
            .into_iter()
            .find(|id| manager.get_plugin(*id).is_some_and(|plugin| plugin.name() == plugin_name))
    }

    pub(crate) fn is_plugin_loaded(
        plugin_name: &str,
        plugin_path: &str
    ) -> Result<bool, PluginManagerError> {
        if find_id_by_name(plugin_name).is_some() {
            return Ok(true);
        }

        let _ = load_plugins(plugin_path)?;
        Ok(find_id_by_name(plugin_name).is_some())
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

    #[allow(unused)]
    pub(crate) fn load_plugin_file(path: &Path) -> Result<i64, PluginManagerError> {
        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();
        manager.load_plugin_file(path)
    }

    #[allow(unused)]
    pub(crate) fn unload_plugin(id: i64) -> Result<(), PluginManagerError> {
        let singleton = instance();
        let mut manager = singleton.inner.lock().unwrap();
        manager.unload_plugin(id)
    }
}
