extern crate glob;

use glob::glob;

use libloading::{Error, Library, Symbol};
use log::LevelFilter;
use Common::Logging::{self, Logger::Log};

use std::{
    any::Any,
    collections::HashMap,
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::Interfaces::{IDomain::IDomain, IDynamic::IDynamic};

use super::IdFactory::IdFactory;

#[derive(Clone)]
pub struct PluginItem {
    pub filename: String,
    lib: Option<Arc<Library>>,
    pub plugin: Option<Arc<Box<dyn IDomain>>>,
}

impl PluginItem {
    pub fn new(filename: &str) -> Self {
        Self {
            lib: None,
            filename: String::from(filename),
            plugin: None,
        }
    }
}

#[derive(Clone)]
pub(crate) struct PluginManager {
    /// <summary>
    /// Gets the plugins path.
    /// </summary>
    /// <value>The plugins path.</value>
    pluginsPath: String,
    /// <summary>
    /// The plugins types.
    /// </summary>   
    plugins: HashMap<i64, Box<PluginItem>>,
}

impl IDynamic for PluginManager {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

unsafe impl Send for PluginManager {}

unsafe impl Sync for PluginManager {}

impl Drop for PluginManager {
    fn drop(&mut self) {
        if !self.plugins.is_empty() {
            self.UnloadPlugins();
        }
    }
}

impl PluginManager {
    pub fn new() -> Self {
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
    pub fn SetPath(&mut self, pluginpath: &str) {
        self.pluginsPath = String::from(pluginpath);
    }

    /// <summary>
    /// Fetch the specified service.
    /// </summary>
    /// <returns>The fetch.</returns>
    /// <param name="service">Service.</param>
    // pub fn Fetch(&mut self, id: i64, service: &'static str) -> Option<&mut dyn IDomain> {
    //     if !self.plugins.contains_key(&id) {
    //         let pluginpath = self.pluginsPath.clone();

    //         if self.LoadPlugins(id, service, pluginpath.as_str()) {
    //             Log::Dump(
    //                 "Loading plugin successfully done.",
    //                 Logging::LogConstants::LOGGERDEF,
    //                 LevelFilter::Info,
    //                 &[],
    //             );
    //         }
    //     }

    //     if self.plugins.contains_key(&id) {
    //         let itemOption =
    //             self.plugins
    //                 .iter()
    //                 .find_map(|(key, val)| if *key == id { Some(val) } else { None });
    //         if let Some(item) = itemOption {
    //             let plug = item.plugin.as_ref().unwrap();
    //             let pluginRef = plug.as_ref().as_ref() as *const dyn IDomain as *mut dyn IDomain;
    //             if let Some(plugin) = unsafe { pluginRef.as_mut() } {
    //                 return Some(plugin);
    //             }
    //         }
    //     }

    //     None
    // }

    /// <summary>
    /// Loads the plugins.
    /// </summary>
    /// <returns><c>true</c>, if plugins was loaded, <c>false</c> otherwise.</returns>
    /// <param name="id">plugin id</param>
    /// <param name="service">service name of plugin</param>
    /// <param name="pluginsPath">Plugins path.</param>
    /// <param name="registration"registration flag</param>
    pub fn LoadPlugins(&mut self, id: i64, service: &'static str, pluginpath: &str) -> bool {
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

        let plugins = glob(absolute_path.as_path().as_os_str().to_str().unwrap()).unwrap();
        for file in plugins {
            if file.is_ok() {
                let filename = file.unwrap();
                let loadResult: Result<PluginItem, Error>;

                loadResult = unsafe { self.LoadPlugin(id, service, filename.to_str().unwrap()) };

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

    pub fn UnloadPlugin(&mut self, id: i64) -> bool {
        let mut result = self.plugins.contains_key(&id);
        if result {
            let pluginOption = self.plugins.remove(&id);
            result = pluginOption.is_some();
            if result {
                let item = pluginOption.unwrap();
                if item.lib.is_some() {
                    result = item.plugin.unwrap().on_plugin_unload(id);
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

    pub fn UnloadPlugins(&mut self) {
        let items = self.plugins.values();
        for plugin in items.into_iter() {
            if plugin.lib.is_some() {
                let lib = plugin.lib.as_ref().unwrap().clone();
                drop(lib);
            }
        }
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
        service: &'static str,
        filename: P,
    ) -> Result<PluginItem, Error> {
        type PluginCreate = fn() -> Box<dyn IDomain>;

        let libresult = Library::new(filename.as_ref());
        let mut item = PluginItem::new(filename.as_ref().to_str().unwrap());

        let mut result = libresult.is_ok();
        if result {
            let filepath: String = filename.as_ref().to_str().unwrap().to_string();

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

                    if service.eq(pluginReference.name()) {
                        result = pluginReference.on_plugin_load(id, service, filepath.as_str());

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
                    return Err(Error::DlSymUnknown);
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
}

pub mod PluginManagerFactory {
    use std::sync::{Mutex, OnceLock};

    use super::{PluginItem, PluginManager};

    pub static mut PLUGIN_ID: i64 = 0x00000000;
    pub const PLUGIN_START_ID: i64 = 0x00ffffff;
    pub const PLUGINFOLDER: &'static str = "PLUGINFOLDER";

    struct SingletonReader {
        inner: Mutex<PluginManager>,
    }

    fn getInstance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(PluginManager::new()),
        })
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn SetPath(pluginpath: &str) {
        let s = getInstance();
        let mut manager = s.inner.lock().unwrap();
        manager.SetPath(pluginpath);
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn LoadPlugin(id: i64, service: &'static str, pluginpath: &str) -> Option<Box<PluginItem>> {
        let s = getInstance();
        let mut manager = s.inner.lock().unwrap();

        let result = manager.LoadPlugins(id, service, pluginpath);
        if result {
            if manager.plugins.contains_key(&id) {
                let itemOption =
                    manager
                        .plugins
                        .iter()
                        .find_map(|(key, val)| if *key == id { Some(val) } else { None });
                if let Some(item) = itemOption {
                    let plug = item.clone();
                    return Some(plug);
                }
            }
        }

        None
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn UnloadPlugin(id: i64) -> bool {
        let s = getInstance();
        let mut manager = s.inner.lock().unwrap();

        manager.UnloadPlugin(id)
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn FindName(id: i64) -> Option<&'static str> {
        let s = getInstance();
        let manager = s.inner.lock().unwrap();

        if manager.plugins.contains_key(&id) {
            let itemOption =
                manager
                    .plugins
                    .iter()
                    .find_map(|(key, val)| if *key == id { Some(val.clone()) } else { None });
            if let Some(item) = itemOption {
                let plug = item.plugin.unwrap().clone();
                return Some(plug.name());
            }
        }

        None
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn FindId(service: &'static str, registration: bool) -> Option<i64> {
        let s = getInstance();
        let manager = s.inner.lock().unwrap();

        let indexOption;

        if registration {
            indexOption = manager.plugins.iter().find(|r| {
                (*r.0 < PLUGIN_START_ID) && r.1.plugin.as_ref().unwrap().name().eq(service)
            });
        } else {
            indexOption = manager.plugins.iter().find(|r| {
                (*r.0 >= PLUGIN_START_ID) && r.1.plugin.as_ref().unwrap().name().eq(service)
            });
        }

        if let Some(index) = indexOption {
            return Some(*index.0);
        }

        None
    }
}
