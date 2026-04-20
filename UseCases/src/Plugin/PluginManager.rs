extern crate glob;

use crate::{ Interfaces::IPlugin::IPlugin, Plugin::Factory::PluginManagerError };
use function_name::named;
use glob::{ glob, GlobError };
use libloading::{ Library, Symbol };
use log::LevelFilter;
use std::{ collections::HashMap, error::Error as StdError, fmt, path::{ Path, PathBuf } };

const PLUGIN_AREA_ID: i64 = 0x00ff_ffff;

#[allow(unused)]
pub(crate) struct PluginItem {
    id: i64,
    path: PathBuf,
    lib: Library,
    plugin: Box<dyn IPlugin>,
}

#[allow(unused)]
impl PluginItem {
    pub(crate) fn id(&self) -> i64 {
        self.id
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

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

impl fmt::Display for PluginManagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPluginPath(path) => {
                write!(f, "invalid plugin path: '{}'", path.display())
            }
            Self::InvalidGlobPattern { pattern, source } => {
                write!(f, "invalid glob pattern '{}': {}", pattern, source)
            }
            Self::LibraryLoad { path, source } => {
                write!(f, "failed to load library '{}': {}", path.display(), source)
            }
            Self::ConstructorLoad { path, symbol, source } => {
                write!(
                    f,
                    "failed to load symbol '{}' from '{}': {}",
                    symbol,
                    path.display(),
                    source
                )
            }
            Self::PluginInitializationFailed { path } => {
                write!(f, "plugin '{}' rejected initialization", path.display())
            }
            Self::PluginAlreadyLoaded { path, id } => {
                write!(f, "plugin '{}' is already loaded with id {}", path.display(), id)
            }
            Self::PluginNotFound { id } => { write!(f, "plugin with id {} not found", id) }
            Self::PluginUnloadFailed { id } => {
                write!(f, "plugin with id {} rejected unload", id)
            }
        }
    }
}

impl StdError for PluginManagerError {}

#[derive(Debug, Default)]
pub(crate) struct LoadPluginsReport {
    pub(crate) loaded_ids: Vec<i64>,
    pub(crate) skipped_already_loaded: Vec<(PathBuf, i64)>,
    pub(crate) scan_errors: Vec<String>,
    pub(crate) load_errors: Vec<String>,
}

#[allow(unused)]
impl LoadPluginsReport {
    pub(crate) fn loaded_count(&self) -> usize {
        self.loaded_ids.len()
    }

    pub(crate) fn has_failures(&self) -> bool {
        !self.scan_errors.is_empty() || !self.load_errors.is_empty()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.loaded_ids.is_empty()
    }
}

#[derive(Debug, Default)]
pub(crate) struct UnloadPluginsReport {
    pub(crate) unloaded_ids: Vec<i64>,
    pub(crate) unload_errors: Vec<(i64, String)>,
}

#[allow(unused)]
impl UnloadPluginsReport {
    pub(crate) fn unloaded_count(&self) -> usize {
        self.unloaded_ids.len()
    }

    pub(crate) fn has_failures(&self) -> bool {
        !self.unload_errors.is_empty()
    }
}

impl Drop for PluginManager {
    fn drop(&mut self) {
        let _ = self.unload_plugins();
    }
}

#[allow(unused)]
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

    pub(crate) fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    pub(crate) fn contains_plugin(&self, id: i64) -> bool {
        self.plugins.contains_key(&id)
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
                                id,
                                path: canonical_path.clone(),
                                lib: plugin.lib,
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
            id,
            path: canonical_path.clone(),
            lib: loaded.lib,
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

        Ok(LoadedPlugin { lib, plugin })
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
    lib: Library,
    plugin: Box<dyn IPlugin>,
}

fn format_glob_error(err: &GlobError) -> String {
    match err.path().to_str() {
        Some(path) => format!("{} ({})", path, err.error()),
        None => err.error().to_string(),
    }
}
