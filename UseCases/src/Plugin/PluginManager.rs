/// Manages the lifecycle of dynamically loaded plugins.
///
/// The `PluginManager` is responsible for discovering, loading, and unloading plugins
/// from shared libraries (`.so`, `.dylib`, `.dll`) at runtime. Plugins are identified
/// by unique `i64` IDs and tracked by their canonical file paths.
///
/// # Constants
/// - `PLUGIN_AREA_ID`: The base ID (`0x00ff_ffff`) from which plugin IDs are assigned.
///
/// # Structures
///
/// ## `PluginItem`
/// Represents a loaded plugin instance, holding its file path and the boxed plugin object.
///
/// ## `PluginManager`
/// The central manager struct. Maintains two maps:
/// - `paths`: Maps canonical [`PathBuf`] to plugin ID.
/// - `plugins`: Maps plugin ID to [`PluginItem`].
///
/// Implements [`Drop`] to automatically unload all plugins when the manager is dropped.
///
/// ## `LoadPluginsReport`
/// A report returned by [`PluginManager::load_plugins`], summarizing:
/// - `loaded_ids`: IDs of successfully loaded plugins.
/// - `skipped_already_loaded`: Plugins that were skipped because they were already loaded.
/// - `scan_errors`: Errors encountered while scanning the plugin directory.
/// - `load_errors`: Errors encountered while loading individual plugins.
///
/// ## `UnloadPluginsReport`
/// A report returned by [`PluginManager::unload_plugins`], summarizing:
/// - `unloaded_ids`: IDs of successfully unloaded plugins.
/// - `unload_errors`: Errors encountered during unloading, paired with their plugin IDs.
///
/// # Methods
///
/// ## `PluginManager::new`
/// Creates a new, empty `PluginManager`.
///
/// ## `PluginManager::plugin_count`
/// Returns the number of currently loaded plugins.
///
/// ## `PluginManager::get_plugin`
/// Returns an immutable reference to the plugin with the given ID, if it exists.
///
/// ## `PluginManager::get_plugin_mut`
/// Returns a mutable reference to the plugin with the given ID, if it exists.
///
/// ## `PluginManager::plugin_ids`
/// Returns a sorted list of all currently loaded plugin IDs.
///
/// ## `PluginManager::load_plugins`
/// Scans the given directory path for platform-appropriate shared libraries and attempts
/// to load each as a plugin. Already-loaded plugins are skipped. Returns a [`LoadPluginsReport`].
///
/// # Errors
/// Returns [`PluginManagerError::InvalidPluginPath`] if the path cannot be converted to a string,
/// or [`PluginManagerError::InvalidGlobPattern`] if the glob pattern is invalid.
///
/// ## `PluginManager::unload_plugins`
/// Unloads all currently loaded plugins. Returns an [`UnloadPluginsReport`].
///
/// ## `PluginManager::unload_plugin`
/// Unloads a single plugin by ID, calling its `on_unload` lifecycle hook.
///
/// # Errors
/// Returns [`PluginManagerError::PluginNotFound`] if no plugin with the given ID exists,
/// or [`PluginManagerError::PluginUnloadFailed`] if the plugin's `on_unload` hook returns `false`.
///
/// ## `PluginManager::load_plugin_file`
/// Loads a plugin from a specific file path. Returns the assigned plugin ID.
///
/// # Errors
/// Returns [`PluginManagerError::PluginAlreadyLoaded`] if the plugin at the given path
/// is already loaded.
///
/// # Platform Support
/// Plugin discovery uses platform-specific glob patterns:
/// - Linux: `*.so`
/// - macOS: `*.dylib`
/// - Windows: `*.dll`
///
/// # Plugin Contract
/// Each plugin shared library must export a `C`-compatible function:
/// ```c
/// Box<dyn IPlugin> Instantiate();
/// ```
/// The plugin's `on_load` hook is called after instantiation, and `on_unload` is called
/// before the plugin is removed from the manager.
extern crate glob;
use crate::{ Interfaces::IPlugin::IPlugin, Plugin::Factory::PluginManagerError };
use function_name::named;
use glob::{ glob, GlobError };
use libloading::{ Library, Symbol };
use log::LevelFilter;
use std::{ collections::HashMap, path::{ Path, PathBuf } };

const PLUGIN_AREA_ID: i64 = 0x00ff_ffff;

pub(crate) struct PluginItem {
    path: PathBuf,
    plugin: Box<dyn IPlugin>,
}

impl PluginItem {
    pub(crate) fn plugin(&self) -> &dyn IPlugin {
        self.plugin.as_ref()
    }

    pub(crate) fn plugin_mut(&mut self) -> &mut dyn IPlugin {
        self.plugin.as_mut()
    }
}

#[derive(Default)]
pub(crate) struct PluginManager {
    pub(crate) paths: HashMap<PathBuf, i64>,
    pub(crate) plugins: HashMap<i64, PluginItem>,
}
#[derive(Debug, Default)]
pub(crate) struct LoadPluginsReport {
    pub(crate) loaded_ids: Vec<i64>,
    pub(crate) skipped_already_loaded: Vec<(PathBuf, i64)>,
    pub(crate) scan_errors: Vec<String>,
    pub(crate) load_errors: Vec<String>,
}

impl LoadPluginsReport {
    pub(crate) fn loaded_count(&self) -> usize {
        self.loaded_ids.len()
    }
}

#[derive(Debug, Default)]
pub(crate) struct UnloadPluginsReport {
    pub(crate) unloaded_ids: Vec<i64>,
    pub(crate) unload_errors: Vec<(i64, String)>,
}

//#[allow(unused)]
impl UnloadPluginsReport {
    pub(crate) fn unloaded_count(&self) -> usize {
        self.unloaded_ids.len()
    }
}

impl Drop for PluginManager {
    fn drop(&mut self) {
        let _ = self.unload_plugins();
    }
}

impl PluginManager {
    pub(crate) fn new() -> Self {
        Self {
            plugins: HashMap::new(),
            paths: HashMap::new(),
        }
    }

    pub(crate) fn plugin_count(&self) -> usize {
        self.plugins.len()
    }

    pub(crate) fn get_plugin(&self, id: i64) -> Option<&dyn IPlugin> {
        self.plugins.get(&id).map(|item| item.plugin())
    }

    pub(crate) fn get_plugin_mut(&mut self, id: i64) -> Option<&mut dyn IPlugin> {
        self.plugins.get_mut(&id).map(|item| item.plugin_mut())
    }

    pub(crate) fn plugin_ids(&self) -> Vec<i64> {
        let mut ids: Vec<i64> = self.plugins.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    #[named]
    pub(crate) fn load_plugins(
        &mut self,
        plugin_path: &str
    ) -> Result<LoadPluginsReport, PluginManagerError> {
        Self::log_debug(&format!("PluginManager::{} invoked ...", function_name!()));

        let pattern = Self::build_plugin_pattern(plugin_path);
        let pattern_str = pattern
            .to_str()
            .ok_or_else(|| PluginManagerError::InvalidPluginPath(pattern.clone()))?;

        let entries = glob(pattern_str).map_err(|source| PluginManagerError::InvalidGlobPattern {
            pattern: pattern_str.to_string(),
            source,
        })?;

        let mut report = LoadPluginsReport::default();

        for entry in entries {
            match entry {
                Ok(filename) => {
                    let canonical_path = Self::normalize_path(&filename);

                    if let Some(existing_id) = self.paths.get(&canonical_path).copied() {
                        report.skipped_already_loaded.push((canonical_path.clone(), existing_id));

                        Self::log_warn(
                            &format!(
                                "Plugin '{}' already loaded with id {}",
                                canonical_path.display(),
                                existing_id
                            )
                        );
                        continue;
                    }

                    match Self::load_plugin(&canonical_path) {
                        Ok(plugin) => {
                            let id = self.next_plugin_id();
                            let item = PluginItem {
                                path: canonical_path.clone(),
                                plugin: plugin.plugin,
                            };

                            self.plugins.insert(id, item);
                            self.paths.insert(canonical_path, id);
                            report.loaded_ids.push(id);
                        }
                        Err(err) => {
                            let msg = err.to_string();
                            report.load_errors.push(msg.clone());

                            Self::log_error(&format!("Plugin loading failed: {}", msg));
                        }
                    }
                }
                Err(err) => {
                    let msg = format!("Plugin scan failed: {}", format_glob_error(&err));
                    report.scan_errors.push(msg.clone());
                    Self::log_error(&msg);
                }
            }
        }

        if report.loaded_ids.is_empty() {
            Self::log_warn("No plugins were loaded ...");
        }

        Ok(report)
    }

    #[named]
    pub(crate) fn unload_plugins(&mut self) -> Result<UnloadPluginsReport, PluginManagerError> {
        Self::log_debug(&format!("PluginManager::{} invoked ...", function_name!()));

        let ids = self.plugin_ids();
        let mut report = UnloadPluginsReport::default();

        for id in ids {
            match self.unload_plugin(id) {
                Ok(()) => {
                    report.unloaded_ids.push(id);
                }
                Err(err) => {
                    let msg = err.to_string();
                    report.unload_errors.push((id, msg.clone()));
                    Self::log_error(&format!("Failed to unload plugin {}: {}", id, msg));
                }
            }
        }

        Ok(report)
    }

    #[named]
    pub(crate) fn unload_plugin(&mut self, id: i64) -> Result<(), PluginManagerError> {
        Self::log_debug(&format!("PluginManager::{} invoked for id {}", function_name!(), id));

        let mut item = self.plugins.remove(&id).ok_or(PluginManagerError::PluginNotFound { id })?;

        if !item.plugin.on_unload() {
            self.plugins.insert(id, item);
            return Err(PluginManagerError::PluginUnloadFailed { id });
        }

        self.paths.remove(&item.path);
        drop(item);

        Ok(())
    }

    pub(crate) fn load_plugin_file(&mut self, path: &Path) -> Result<i64, PluginManagerError> {
        let canonical_path = Self::normalize_path(path);

        if let Some(existing_id) = self.paths.get(&canonical_path).copied() {
            return Err(PluginManagerError::PluginAlreadyLoaded {
                path: canonical_path,
                id: existing_id,
            });
        }

        let loaded = Self::load_plugin(&canonical_path)?;
        let id = self.next_plugin_id();

        let item = PluginItem {
            path: canonical_path.clone(),
            plugin: loaded.plugin,
        };

        self.plugins.insert(id, item);
        self.paths.insert(canonical_path, id);

        Ok(id)
    }

    #[allow(improper_ctypes_definitions)]
    fn load_plugin(path: &Path) -> Result<LoadedPlugin, PluginManagerError> {
        type PluginCreate = unsafe extern "C" fn() -> Box<dyn IPlugin>;

        let lib = (unsafe { Library::new(path) }).map_err(|source| PluginManagerError::LibraryLoad {
            path: path.to_path_buf(),
            source,
        })?;

        let constructor: Symbol<PluginCreate> = (unsafe { lib.get(b"Instantiate") }).map_err(
            |source| {
                PluginManagerError::ConstructorLoad {
                    path: path.to_path_buf(),
                    symbol: "Instantiate",
                    source,
                }
            }
        )?;

        let mut plugin = unsafe { constructor() };

        if !plugin.on_load() {
            return Err(PluginManagerError::PluginInitializationFailed {
                path: path.to_path_buf(),
            });
        }

        Ok(LoadedPlugin { plugin })
    }

    fn next_plugin_id(&self) -> i64 {
        self.plugins
            .keys()
            .copied()
            .max()
            .map_or(PLUGIN_AREA_ID, |max_id| max_id + 1)
    }

    fn build_plugin_pattern(plugin_path: &str) -> PathBuf {
        Path::new(plugin_path).join(Self::library_glob())
    }

    fn library_glob() -> &'static str {
        #[cfg(target_os = "linux")]
        {
            "*.so"
        }
        #[cfg(target_os = "macos")]
        {
            "*.dylib"
        }
        #[cfg(target_os = "windows")]
        {
            "*.dll"
        }
    }

    fn normalize_path(path: &Path) -> PathBuf {
        match path.canonicalize() {
            Ok(p) => p,
            Err(_) => path.to_path_buf(),
        }
    }

    fn log_debug(message: &str) {
        Common::Logging::Logger::Log::Dump(
            "{}",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Debug,
            &[message]
        );
    }

    fn log_warn(message: &str) {
        Common::Logging::Logger::Log::Dump(
            "{}",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Warn,
            &[message]
        );
    }

    fn log_error(message: &str) {
        Common::Logging::Logger::Log::Dump(
            "{}",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Error,
            &[message]
        );
    }
}

struct LoadedPlugin {
    plugin: Box<dyn IPlugin>,
}

fn format_glob_error(err: &GlobError) -> String {
    match err.path().to_str() {
        Some(path) => format!("{} ({})", path, err.error()),
        None => err.error().to_string(),
    }
}
