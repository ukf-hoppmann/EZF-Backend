extern crate glob;

use glob::glob;

use libloading::{Error, Library, Symbol};
use log::LevelFilter;
use Common::Logging::{self, Logger::Log};

use std::{
    collections::HashMap,
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::Interfaces::IPlugin::IPlugin;

use super::{IdFactory::IdFactory, PluginItem, PluginManagerFactory};

type PluginCreate = fn() -> Box<dyn IPlugin>;

#[derive(Clone)]
pub(crate) struct PluginManager {
    /// <summary>
    /// Gets the plugins path.
    /// </summary>
    /// <value>The plugins path.</value>
    pub(crate) pluginsPath: String,
    /// <summary>
    /// The plugins types.
    /// </summary>   
    pub(crate) plugins: HashMap<i64, Box<PluginItem>>,
}

impl Drop for PluginManager {
    fn drop(&mut self) {
        self.UnloadPlugins();
    }
}

impl PluginManager {
    pub(crate) fn new() -> Self {
        Self {
            pluginsPath: String::default(),
            plugins: HashMap::new(),
        }
    }

    /// <summary>
    /// Set the path for plugin loading
    /// </summary>
    /// <param name="pluginsPath">Plugins path.</param>
    /// <param name="binaryPath">Binary folder.</param>
    pub(crate) fn SetPath(&mut self, pluginpath: &str) {
        self.pluginsPath = String::from(pluginpath);
    }

    /// <summary>
    /// Loads the plugins.
    /// </summary>
    /// <returns><c>true</c>, if plugins was loaded, <c>false</c> otherwise.</returns>
    /// <param name="id">plugin id</param>
    /// <param name="service">service name of plugin</param>
    /// <param name="pluginsPath">Plugins path.</param>
    /// <param name="registration"registration flag</param>
    pub(crate) fn LoadPlugins(&mut self, pluginpath: &str) -> bool {
        self.pluginsPath = String::from(pluginpath);

        let path = self.pluginsPath.clone();

        let base = PathBuf::from(path);

        #[cfg(target_os = "linux")]
        let libname: &str = "*.so";
        #[cfg(target_os = "macos")]
        let libname: &str = "*.dylib";
        #[cfg(target_os = "windows")]
        let libname: &str = "*.dll";

        let absolute_path = base.join(libname);

        let mut id = PluginManagerFactory::PLUGIN_AREA_ID;
        let plugins = glob(absolute_path.as_path().as_os_str().to_str().unwrap()).unwrap();
        for file in plugins {
            if file.is_ok() {
                let filename = file.unwrap();
                let loadResult: Result<PluginItem, Error>;

                loadResult = unsafe { self.LoadPlugin(id, filename.to_str().unwrap()) };

                if loadResult.is_ok() {
                    let ref item = loadResult.unwrap();
                    if !self.plugins.contains_key(&id) {
                        self.plugins.insert(id, Box::new(item.clone()));
                    }
                } else {
                    let ref err = loadResult.err().unwrap();
                    if !Error::DlOpenUnknown
                        .to_string()
                        .eq(err.to_string().as_str())
                    {
                        let path = Path::new(filename.as_os_str());
                        let file = path.file_name().unwrap().to_str().unwrap();

                        Log::Dump(
                            "Plugin '{}' loading with error(s): {}",
                            Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Error,
                            &[file, err.to_string().as_str()],
                        );
                    }
                }
            } else {
                Log::Dump(
                    "Anything was wrong with the plugin: {}",
                    Logging::LogConstants::LOGGERDEF,
                    LevelFilter::Error,
                    &[file.err().unwrap().to_string().as_str()],
                );
            }

            id += 1;
        }

        let result = !self.plugins.is_empty();
        if !result {
            Log::Dump(
                "No plugins has been loaded ...",
                Logging::LogConstants::LOGGERDEF,
                LevelFilter::Warn,
                &[],
            );
        }

        result
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub(crate) fn UnloadPlugins(&mut self) -> bool {
        let mut vec = Vec::default();
        for item in self.plugins.iter() {
            vec.push(*item.0);
        }

        for id in vec.iter() {
            unsafe { self.UnloadPlugin(*id) };
        }

        0 == self.plugins.len()
    }

    /// <summary>
    /// Loads the single plugin.
    /// </summary>
    /// <returns><c>true</c>, if plugins was loaded, <c>false</c> otherwise.</returns>
    /// <param name="id">plugin id</param>
    /// <param name="service">service name of plugin</param>
    /// <param name="filename">the name of the </param>
    /// <param name="registration"registration flag</param>
    unsafe fn LoadPlugin<P: AsRef<OsStr>>(
        &mut self,
        id: i64,
        filename: P,
    ) -> Result<PluginItem, Error> {
        let libresult = Library::new(filename.as_ref());
        let mut item = PluginItem::default();

        let mut result = libresult.is_ok();
        if result {
            let lib = libresult.unwrap();

            let constructorResult: Result<Symbol<PluginCreate>, Error> =
                lib.get("Instantiate".as_bytes());

            result = constructorResult.is_ok();
            if result {
                let created = IdFactory::CreatePluginId(id);

                if created {
                    let constructor = constructorResult.unwrap();
                    let boxed_raw = constructor();

                    let pluginReference = Arc::new(boxed_raw);
                    let reference =
                        pluginReference.as_ref().as_ref() as *const dyn IPlugin as *mut dyn IPlugin;
                    if let Some(plugin) = reference.as_mut() {
                        result = plugin.on_plugin_load();
                    }

                    if result {
                        item.plugin = Some(pluginReference);
                        item.lib = Some(Arc::new(lib));
                    } else {
                        return Err(Error::IncompatibleSize);
                    }
                } else {
                    return Err(Error::DlOpenUnknown);
                }
            } else {
                let err = constructorResult.err().unwrap();
                return Err(err);
            }
        } else {
            let err = libresult.err().unwrap();
            return Err(err);
        }

        Ok(item)
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    ///
    /// # Safety
    ///
    /// .
    unsafe fn UnloadPlugin(&mut self, id: i64) -> bool {
        let mut result = self.plugins.contains_key(&id);
        if result {
            let pluginOption = self.plugins.remove(&id);
            result = pluginOption.is_some();
            if result {
                let item = pluginOption.unwrap();
                if item.lib.is_some() {
                    let reference = item.plugin.as_ref().unwrap().as_ref().as_ref()
                        as *const dyn IPlugin
                        as *mut dyn IPlugin;
                    if let Some(plugin) = reference.as_mut() {
                        result = plugin.on_plugin_unload();
                    }

                    result = result && IdFactory::RemovePluginId(id);

                    if result {
                        let lib = item.lib.unwrap();
                        drop(lib);
                    }
                }
            }
        }

        result
    }
}
