extern crate glob;

use crate::Interfaces::IPlugin::IPlugin;
use function_name::named;
use glob::glob;
use libloading::{ Error, Library, Symbol };
use log::LevelFilter;
use std::{ collections::HashMap, ffi::OsStr, path::{ Path, PathBuf } };

const PLUGIN_AREA_ID: i64 = 0x00ff_ffff;

#[derive(Default)]
pub(crate) struct PluginItem {
    lib: Option<Library>,
    pub(crate) plugin: Option<Box<dyn IPlugin>>,
}

#[derive(Default)]
pub(crate) struct PluginManager {
    pub(crate) plugins: HashMap<i64, Box<PluginItem>>,
}

impl Drop for PluginManager {
    fn drop(&mut self) {
        let _ = self.UnloadPlugins();
    }
}

impl PluginManager {
    pub(crate) fn new() -> Self {
        Self {
            plugins: HashMap::new(),
        }
    }

    #[named]
    pub(crate) fn LoadPlugins(&mut self, pluginpath: &str) -> bool {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Debug,
            &[&format!("PluginManager::{}", function_name!())]
        );

        let pattern = Self::build_plugin_pattern(pluginpath);
        let pattern_str = match pattern.to_str() {
            Some(value) => value,
            None => {
                Common::Logging::Logger::Log::Dump(
                    "Plugin path is invalid: '{}'",
                    Common::Logging::LogConstants::LOGGERDEF,
                    LevelFilter::Error,
                    &[pluginpath]
                );
                return false;
            }
        };

        let entries = match glob(pattern_str) {
            Ok(entries) => entries,
            Err(err) => {
                Common::Logging::Logger::Log::Dump(
                    "Invalid plugin search pattern '{}': {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    LevelFilter::Error,
                    &[pattern_str, err.to_string().as_str()]
                );
                return false;
            }
        };

        let mut next_id = self.next_plugin_id();

        for entry in entries {
            match entry {
                Ok(filename) =>
                    match self.LoadPlugin(&filename) {
                        Ok(loaded_plugin) => {
                            self.plugins.insert(next_id, Box::new(loaded_plugin));
                            next_id += 1;
                        }
                        Err(err) => {
                            if err.to_string() != Error::DlOpenUnknown.to_string() {
                                let file_name = filename
                                    .file_name()
                                    .and_then(|f| f.to_str())
                                    .unwrap_or("<unknown>");

                                Common::Logging::Logger::Log::Dump(
                                    "Plugin '{}' loading failed: {}",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    LevelFilter::Error,
                                    &[file_name, err.to_string().as_str()]
                                );
                            }
                        }
                    }
                Err(err) => {
                    Common::Logging::Logger::Log::Dump(
                        "Plugin scan failed: {}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        LevelFilter::Error,
                        &[err.to_string().as_str()]
                    );
                }
            }
        }

        let result = !self.plugins.is_empty();
        if !result {
            Common::Logging::Logger::Log::Dump(
                "No plugins were loaded ...",
                Common::Logging::LogConstants::LOGGERDEF,
                LevelFilter::Warn,
                &[]
            );
        }

        result
    }

    #[named]
    pub(crate) fn UnloadPlugins(&mut self) -> bool {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Debug,
            &[&format!("PluginManager::{}", function_name!())]
        );

        let ids: Vec<i64> = self.plugins.keys().copied().collect();

        for id in ids {
            let _ = self.UnloadPlugin(id);
        }

        self.plugins.is_empty()
    }

    #[allow(improper_ctypes_definitions)]
    fn LoadPlugin<P: AsRef<OsStr>>(&mut self, filename: P) -> Result<PluginItem, Error> {
        type PluginCreate = unsafe extern "C" fn() -> Box<dyn IPlugin>;

        let lib = (unsafe { Library::new(filename.as_ref()) })?;
        let constructor: Symbol<PluginCreate> = (unsafe { lib.get(b"Instantiate") })?;
        let mut plugin = unsafe { constructor() };

        if !plugin.on_load() {
            return Err(Error::IncompatibleSize);
        }

        Ok(PluginItem {
            lib: Some(lib),
            plugin: Some(plugin),
        })
    }

    fn UnloadPlugin(&mut self, id: i64) -> bool {
        let mut item = match self.plugins.remove(&id) {
            Some(item) => item,
            None => {
                return false;
            }
        };

        let mut plugin = match item.plugin.take() {
            Some(plugin) => plugin,
            None => {
                return false;
            }
        };

        let result = plugin.on_unload();

        if result {
            let _ = item.lib.take();
        } else {
            item.plugin = Some(plugin);
            self.plugins.insert(id, item);
        }

        result
    }

    fn next_plugin_id(&self) -> i64 {
        self.plugins
            .keys()
            .copied()
            .max()
            .map_or(PLUGIN_AREA_ID, |max_id| max_id + 1)
    }

    fn build_plugin_pattern(pluginpath: &str) -> PathBuf {
        Path::new(pluginpath).join(Self::library_glob())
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
}
