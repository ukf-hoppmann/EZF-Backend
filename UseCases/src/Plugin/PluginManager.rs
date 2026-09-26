//! Manages dynamic runtime plugins by discovering shared libraries, loading/unloading plugin instances,
//! and maintaining a validated plugin catalog.
//!
//! # Responsibilities
//! - Scans a plugin directory using OS-specific library patterns (`*.so`, `*.dylib`, `*.dll`).
//! - Loads plugin libraries and resolves the `InstantiateV6` constructor symbol.
//! - Initializes plugins via `on_load()` and validates runtime/plugin-manifest name consistency.
//! - Tracks loaded plugins by stable IDs and canonicalized file paths.
//! - Rebuilds and validates a `PluginCatalog` from loaded plugin manifests after state changes.
//! - Unloads plugins safely via `on_unload()` and supports best-effort cleanup on drop.
//!
//! # Lifecycle
//! 1. **Discovery**: Files are matched using a glob pattern in the configured plugin directory.
//! 2. **Load**: A shared library is opened and `InstantiateV6` is invoked to create `Box<dyn IPlugin>`.
//! 3. **Validation**: `on_load()` must succeed and plugin runtime name must match manifest name.
//! 4. **Registration**: Plugin is inserted into internal maps (`id -> item`, `path -> id`), then catalog is rebuilt.
//! 5. **Unload**: Plugin receives `on_unload()`, is removed from maps, and catalog is rebuilt.
//!
//! # Error Handling
//! - Load and unload operations return structured reports containing successes and per-item failures.
//! - Recoverable issues (scan errors, per-plugin load failures) are collected without aborting full batch operations.
//! - Internal consistency is preserved by rolling back insertion if catalog rebuild fails.
//!
//! # Safety Notes
//! - Dynamic library loading and symbol resolution are inherently `unsafe` and rely on ABI compatibility.
//! - The constructor symbol is expected to have signature `unsafe extern "C" fn(PluginHostServices) -> Box<dyn IPlugin>`.
//! - The loaded `Library` is retained alongside the plugin instance to ensure symbol/code validity for plugin lifetime.
//!
//! # Logging
//! Emits debug/warn/error logs for invocation tracing, scan/load failures, and unload failures.
extern crate glob;
use crate::{
    Interfaces::IPlugin::IPlugin,
    Plugin::{ ApiContract::{ PluginCatalog, PluginHostServices, PluginLogLevel, PluginManifest }, Factory::PluginManagerError },
};
use function_name::named;
use glob::{ glob, GlobError };
use libloading::{ Library, Symbol };
use log::LevelFilter;
use std::{ collections::HashMap, path::{ Path, PathBuf } };

const PLUGIN_AREA_ID: i64 = 0x00ff_ffff;

pub(crate) struct PluginItem {
    path: PathBuf,
    manifest: PluginManifest,
    plugin: Option<Box<dyn IPlugin>>,
    #[allow(dead_code)]
    library: Library,
}

impl PluginItem {
    pub(crate) fn plugin(&self) -> Option<&dyn IPlugin> {
        self.plugin.as_deref()
    }

    pub(crate) fn plugin_mut(&mut self) -> Option<&mut dyn IPlugin> {
        match self.plugin.as_mut() {
            Some(plugin) => Some(plugin.as_mut()),
            None => None,
        }
    }

    pub(crate) fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    fn unload(&mut self) -> bool {
        let Some(plugin) = self.plugin.as_mut() else {
            return true;
        };

        if !plugin.on_unload() {
            return false;
        }

        drop(self.plugin.take());
        true
    }
}

impl Drop for PluginItem {
    fn drop(&mut self) {
        if let Some(mut plugin) = self.plugin.take() {
            let _ = plugin.on_unload();
            drop(plugin);
        }
    }
}

#[derive(Default)]
pub(crate) struct PluginManager {
    pub(crate) paths: HashMap<PathBuf, i64>,
    pub(crate) plugins: HashMap<i64, PluginItem>,
    catalog: PluginCatalog,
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
        Self::default()
    }

    pub(crate) fn plugin_count(&self) -> usize {
        self.plugins.len()
    }

    pub(crate) fn get_plugin(&self, id: i64) -> Option<&dyn IPlugin> {
        self.plugins.get(&id).and_then(PluginItem::plugin)
    }

    pub(crate) fn get_plugin_mut(&mut self, id: i64) -> Option<&mut dyn IPlugin> {
        self.plugins.get_mut(&id).and_then(PluginItem::plugin_mut)
    }

    pub(crate) fn get_manifest(&self, id: i64) -> Option<&PluginManifest> {
        self.plugins.get(&id).map(PluginItem::manifest)
    }

    pub(crate) fn catalog(&self) -> PluginCatalog {
        self.catalog.clone()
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
            pattern: pattern_str.to_owned(),
            source,
        })?;

        let mut report = LoadPluginsReport::default();

        for entry in entries {
            match entry {
                Ok(filename) => {
                    let canonical_path = Self::normalize_path(&filename);
                    if let Some(existing_id) = self.paths.get(&canonical_path).copied() {
                        report.skipped_already_loaded.push((canonical_path, existing_id));
                        continue;
                    }

                    match self.insert_plugin(&canonical_path) {
                        Ok(id) => report.loaded_ids.push(id),
                        Err(error) => {
                            let message = error.to_string();
                            report.load_errors.push(message.clone());
                            Self::log_error(&format!("Plugin loading failed: {message}"));
                        }
                    }
                }
                Err(error) => {
                    let message = format!("Plugin scan failed: {}", format_glob_error(&error));
                    report.scan_errors.push(message.clone());
                    Self::log_error(&message);
                }
            }
        }

        if report.loaded_ids.is_empty() && report.skipped_already_loaded.is_empty() {
            Self::log_warn("No plugins were found in the configured plugin directory.");
        }

        self.rebuild_catalog()?;
        Ok(report)
    }

    pub(crate) fn load_plugin_file(&mut self, path: &Path) -> Result<i64, PluginManagerError> {
        let canonical_path = Self::normalize_path(path);
        if let Some(existing_id) = self.paths.get(&canonical_path).copied() {
            return Err(PluginManagerError::PluginAlreadyLoaded {
                path: canonical_path,
                id: existing_id,
            });
        }

        self.insert_plugin(&canonical_path)
    }

    fn insert_plugin(&mut self, canonical_path: &Path) -> Result<i64, PluginManagerError> {
        let loaded = Self::load_plugin(canonical_path)?;
        let id = self.next_plugin_id();
        let item = PluginItem {
            path: canonical_path.to_path_buf(),
            manifest: loaded.manifest,
            plugin: Some(loaded.plugin),
            library: loaded.library,
        };

        self.plugins.insert(id, item);
        self.paths.insert(canonical_path.to_path_buf(), id);

        if let Err(error) = self.rebuild_catalog() {
            self.paths.remove(canonical_path);
            self.plugins.remove(&id);
            return Err(error);
        }

        Ok(id)
    }

    #[named]
    pub(crate) fn unload_plugins(&mut self) -> Result<UnloadPluginsReport, PluginManagerError> {
        Self::log_debug(&format!("PluginManager::{} invoked ...", function_name!()));
        let ids = self.plugin_ids();
        let mut report = UnloadPluginsReport::default();

        for id in ids {
            match self.unload_plugin(id) {
                Ok(()) => report.unloaded_ids.push(id),
                Err(error) => {
                    let message = error.to_string();
                    report.unload_errors.push((id, message.clone()));
                    Self::log_error(&format!("Failed to unload plugin {id}: {message}"));
                }
            }
        }

        Ok(report)
    }

    #[named]
    pub(crate) fn unload_plugin(&mut self, id: i64) -> Result<(), PluginManagerError> {
        Self::log_debug(&format!("PluginManager::{} invoked for id {id}", function_name!()));
        let mut item = self.plugins.remove(&id).ok_or(PluginManagerError::PluginNotFound { id })?;

        if !item.unload() {
            self.plugins.insert(id, item);
            return Err(PluginManagerError::PluginUnloadFailed { id });
        }

        self.paths.remove(&item.path);
        drop(item);
        self.rebuild_catalog()?;
        Ok(())
    }

    fn rebuild_catalog(&mut self) -> Result<(), PluginManagerError> {
        let manifests = self
            .plugin_ids()
            .into_iter()
            .filter_map(|id| self.get_manifest(id).cloned())
            .collect::<Vec<_>>();
        self.catalog = PluginCatalog::from_manifests(manifests).map_err(|error|
            PluginManagerError::InvalidCatalog(error)
        )?;
        Ok(())
    }

    fn load_plugin(path: &Path) -> Result<LoadedPlugin, PluginManagerError> {
        #[allow(improper_ctypes_definitions)]
        type PluginCreate = unsafe extern "C" fn(PluginHostServices) -> Box<dyn IPlugin>;

        let library = (unsafe { Library::new(path) }).map_err(|source| {
            PluginManagerError::LibraryLoad {
                path: path.to_path_buf(),
                source,
            }
        })?;

        let mut plugin = {
            let constructor: Symbol<PluginCreate> = (
                unsafe {
                    library.get(b"InstantiateV6")
                }
            ).map_err(|source| PluginManagerError::ConstructorLoad {
                path: path.to_path_buf(),
                symbol: "InstantiateV6",
                source,
            })?;
            unsafe { constructor(PluginHostServices::new(host_log)) }
        };

        if !plugin.on_load() {
            let _ = plugin.on_unload();
            return Err(PluginManagerError::PluginInitializationFailed {
                path: path.to_path_buf(),
            });
        }

        let plugin_name = plugin.name();
        let manifest = plugin.manifest();
        if !plugin_name.eq_ignore_ascii_case(&manifest.name) {
            let manifest_name = manifest.name.clone();
            let _ = plugin.on_unload();
            return Err(PluginManagerError::PluginNameMismatch {
                path: path.to_path_buf(),
                runtime_name: plugin_name,
                manifest_name: manifest_name,
            });
        }

        Ok(LoadedPlugin {
            plugin,
            library,
            manifest,
        })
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
        path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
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

    unsafe extern "C" fn host_log(
        level: PluginLogLevel,
        message_ptr: *const u8,
        message_len: usize,
    ) {
        let message = if message_len == 0 {
            "".to_owned()
        } else if message_ptr.is_null() {
            "<plugin logger supplied a null message pointer>".to_owned()
        } else {
            let bytes = unsafe { std::slice::from_raw_parts(message_ptr, message_len) };
            String::from_utf8_lossy(bytes).into_owned()
        };

        let level_filter = match level {
            PluginLogLevel::Error => LevelFilter::Error,
            PluginLogLevel::Warn => LevelFilter::Warn,
            PluginLogLevel::Info => LevelFilter::Info,
            PluginLogLevel::Debug => LevelFilter::Debug,
            PluginLogLevel::Trace => LevelFilter::Trace,
        };

        Common::Logging::Logger::Log::Dump(
            "{}",
            Common::Logging::LogConstants::LOGGERDEF,
            level_filter,
            &[message.as_str()],
        );
    }

struct LoadedPlugin {
    plugin: Box<dyn IPlugin>,
    library: Library,
    manifest: PluginManifest,
}

fn format_glob_error(error: &GlobError) -> String {
    match error.path().to_str() {
        Some(path) => format!("{} ({})", path, error.error()),
        None => error.error().to_string(),
    }
}
