//! Manages dynamic runtime plugins by discovering shared libraries, loading plugin instances,
//! and maintaining a validated plugin catalog.
//!
//! The manager lock protects only registry metadata. Plugin callbacks are deliberately executed
//! through per-plugin runtime locks after the manager lock has been released. This prevents a
//! plugin from deadlocking the factory by calling back into another plugin (for example a domain
//! plugin invoking the database plugin).
extern crate glob;
use crate::{
    Plugin::IPlugin::IPlugin,
    Plugin::{
        ApiContract::{ database_executor, PluginCatalog, PluginHostServices, PluginLogLevel, PluginManifest },
        Factory::PluginManagerError,
    },
};
use glob::{ glob, GlobError };
use libloading::{ Library, Symbol };
use log::LevelFilter;
use std::{ collections::HashMap, path::{ Path, PathBuf }, sync::{ Arc, Mutex } };

const PLUGIN_AREA_ID: i64 = 0x00ff_ffff;

/// Runtime state of one loaded plugin.
///
/// The dynamic library is intentionally owned by the same mutex-protected allocation as the
/// plugin object. Runtime handles can therefore outlive registry membership without unloading
/// executable code while another caller still holds a handle.
pub(crate) struct PluginRuntime {
    plugin: Option<Box<dyn IPlugin>>,
    #[allow(dead_code)]
    library: Library,
}

impl PluginRuntime {
    pub(crate) fn execute<R, F>(runtime: &Arc<Mutex<Self>>, func: F) -> Option<R>
        where F: FnOnce(&mut dyn IPlugin) -> R
    {
        let mut runtime = runtime.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        runtime.plugin.as_mut().map(|plugin| func(plugin.as_mut()))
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

impl Drop for PluginRuntime {
    fn drop(&mut self) {
        if let Some(mut plugin) = self.plugin.take() {
            let _ = plugin.on_unload();
            drop(plugin);
        }
    }
}

pub(crate) struct PluginItem {
    path: PathBuf,
    manifest: PluginManifest,
    runtime: Arc<Mutex<PluginRuntime>>,
}

impl PluginItem {
    pub(crate) fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    pub(crate) fn runtime(&self) -> Arc<Mutex<PluginRuntime>> {
        Arc::clone(&self.runtime)
    }

    pub(crate) fn unload(&mut self) -> bool {
        let mut runtime = self.runtime.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        runtime.unload()
    }
}

#[derive(Default)]
pub(crate) struct PluginManager {
    pub(crate) paths: HashMap<PathBuf, i64>,
    pub(crate) plugins: HashMap<i64, PluginItem>,
    catalog: PluginCatalog,
}

impl PluginManager {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn plugin_count(&self) -> usize {
        self.plugins.len()
    }

    pub(crate) fn get_runtime(&self, id: i64) -> Option<Arc<Mutex<PluginRuntime>>> {
        self.plugins.get(&id).map(PluginItem::runtime)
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

    /// Discovers plugin library paths without loading or executing any plugin code.
    pub(crate) fn discover_plugin_paths(
        plugin_path: &str
    ) -> Result<Vec<Result<PathBuf, String>>, PluginManagerError> {
        let pattern = Self::build_plugin_pattern(plugin_path);
        let pattern_str = pattern
            .to_str()
            .ok_or_else(|| PluginManagerError::InvalidPluginPath(pattern.clone()))?;

        let entries = glob(pattern_str).map_err(|source| PluginManagerError::InvalidGlobPattern {
            pattern: pattern_str.to_owned(),
            source,
        })?;

        Ok(
            entries
                .map(|entry|
                    entry
                        .map(|path| Self::normalize_path(path.as_path()))
                        .map_err(|error| format_glob_error(&error))
                )
                .collect()
        )
    }

    /// Builds a candidate catalog without mutating manager state.
    pub(crate) fn catalog_with_manifest(
        &self,
        manifest: &PluginManifest
    ) -> Result<PluginCatalog, PluginManagerError> {
        let mut manifests = self
            .plugin_ids()
            .into_iter()
            .filter_map(|id| self.get_manifest(id).cloned())
            .collect::<Vec<_>>();
        manifests.push(manifest.clone());
        PluginCatalog::from_manifests(manifests).map_err(PluginManagerError::InvalidCatalog)
    }

    /// Registers a fully initialized plugin. No plugin callback is invoked here.
    pub(crate) fn insert_loaded_plugin(
        &mut self,
        canonical_path: &Path,
        loaded: LoadedPlugin,
        catalog: PluginCatalog
    ) -> i64 {
        let id = self.next_plugin_id();
        let item = PluginItem {
            path: canonical_path.to_path_buf(),
            manifest: loaded.manifest.clone(),
            runtime: Arc::new(
                Mutex::new(PluginRuntime {
                    plugin: Some(loaded.plugin),
                    library: loaded.library,
                })
            ),
        };

        self.plugins.insert(id, item);
        self.paths.insert(canonical_path.to_path_buf(), id);
        self.catalog = catalog;
        id
    }

    /// Detaches a plugin from the registry without invoking plugin lifecycle code.
    pub(crate) fn detach_plugin(&mut self, id: i64) -> Result<PluginItem, PluginManagerError> {
        let manifests = self
            .plugin_ids()
            .into_iter()
            .filter(|plugin_id| *plugin_id != id)
            .filter_map(|plugin_id| self.get_manifest(plugin_id).cloned())
            .collect::<Vec<_>>();
        let new_catalog = PluginCatalog::from_manifests(manifests).map_err(
            PluginManagerError::InvalidCatalog
        )?;

        let item = self.plugins.remove(&id).ok_or(PluginManagerError::PluginNotFound { id })?;
        self.paths.remove(&item.path);
        self.catalog = new_catalog;
        Ok(item)
    }

    /// Restores a previously detached plugin. No plugin callback is invoked here.
    pub(crate) fn restore_plugin(&mut self, id: i64, item: PluginItem) {
        self.paths.insert(item.path.clone(), id);
        self.plugins.insert(id, item);
        let _ = self.rebuild_catalog();
    }

    fn rebuild_catalog(&mut self) -> Result<(), PluginManagerError> {
        let manifests = self
            .plugin_ids()
            .into_iter()
            .filter_map(|id| self.get_manifest(id).cloned())
            .collect::<Vec<_>>();
        self.catalog = PluginCatalog::from_manifests(manifests).map_err(
            PluginManagerError::InvalidCatalog
        )?;
        Ok(())
    }

    pub(crate) fn load_plugin(path: &Path) -> Result<LoadedPlugin, PluginManagerError> {
        #[allow(improper_ctypes_definitions)]
        type PluginCreate = unsafe extern "C" fn(PluginHostServices) -> Box<dyn IPlugin>;

        let library = (unsafe { Library::new(path) }).map_err(|source| {
            PluginManagerError::LibraryLoad {
                path: path.to_path_buf(),
                source,
            }
        })?;

        let (mut plugin, host_services, _plugin_directory_bytes) = {
            let constructor: Symbol<PluginCreate> = (
                unsafe {
                    library.get(b"InstantiateV6")
                }
            ).map_err(|source| PluginManagerError::ConstructorLoad {
                path: path.to_path_buf(),
                symbol: "InstantiateV6",
                source,
            })?;
            let plugin_directory = path.parent().unwrap_or_else(|| Path::new("."));
            let (plugin_directory_descriptor, plugin_directory_bytes) =
                crate::Plugin::ApiContract::PluginDirectory::from_path(plugin_directory);
            let host_services = PluginHostServices::new(
                host_log,
                database_executor(),
                plugin_directory_descriptor,
            );

            // `plugin_directory_bytes` remains alive through `InstantiateV6` and plugin
            // initialization. Plugins must copy the directory if they retain it.
            let plugin = unsafe { constructor(host_services) };
            (plugin, host_services, plugin_directory_bytes)
        };

        // IMPORTANT: plugin initialization happens before registration, and therefore without the
        // global manager lock. A plugin can safely call back into Factory during on_load().
        if !plugin.on_load_with_host(&host_services) {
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
                manifest_name,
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

    pub(crate) fn normalize_path(path: &Path) -> PathBuf {
        path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
    }
}

unsafe extern "C" fn host_log(level: PluginLogLevel, message_ptr: *const u8, message_len: usize) {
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
        &[message.as_str()]
    );
}

pub(crate) struct LoadedPlugin {
    plugin: Box<dyn IPlugin>,
    library: Library,
    manifest: PluginManifest,
}

impl LoadedPlugin {
    pub(crate) fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
}

fn format_glob_error(error: &GlobError) -> String {
    match error.path().to_str() {
        Some(path) => format!("{} ({})", path, error.error()),
        None => error.error().to_string(),
    }
}
