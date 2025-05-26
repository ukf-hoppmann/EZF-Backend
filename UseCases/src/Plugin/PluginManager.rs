/// External crate `glob` is used for pattern matching on file paths,
/// allowing for flexible file searching using Unix shell-style wildcards.
///
/// For more information, see: https://docs.rs/glob
extern crate glob;
use crate::Interfaces::IPlugin::IPlugin;
use function_name::named;
use glob::glob;
use libloading::{Error, Library, Symbol};
use log::LevelFilter;
use std::{
    collections::HashMap,
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Arc,
};

/*
 * This constant represents the plugin area id
 */
const PLUGIN_AREA_ID: i64 = 0x00ffffff;
/*
 * This constant represents the plugin folder
 */
// const PLUGINFOLDER: &'static str = "PLUGINFOLDER";

/*
 * This struct represents the plugin item
 */
#[derive(Default)]
pub(crate) struct PluginItem {
    /*
     * This field represents the library
     */
    lib: Option<Arc<Library>>,
    /*
     * This field represents the plugin
     */
    pub(crate) plugin: Option<Arc<Box<dyn IPlugin>>>,
}

/*
 * This struct represents the plugin manager
 */
#[derive(Default)]
pub(crate) struct PluginManager {
    /*
     * This field represents the plugins
     */
    pub(crate) plugins: HashMap<i64, Box<PluginItem>>,
}

/*
 * This implementation is used to implement the Drop trait
 */
impl Drop for PluginManager {
    /*
     * This function is called when the plugin manager is dropped
     */
    fn drop(&mut self) {
        self.UnloadPlugins();
    }
}

/*
 * This implementation is used to implement the PluginManager
 */
impl PluginManager {
    /*
     * This function is used to create a new instance of the plugin manager
     */
    pub(crate) fn new() -> Self {
        Self {
            plugins: HashMap::new(),
        }
    }

    /*
     * This function is used to load the plugins
     */
    #[named]
    pub(crate) fn LoadPlugins(&mut self, pluginpath: &'static str) -> bool {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("PluginManager::".to_string() + function_name!())],
        );

        #[cfg(target_os = "linux")]
        let libname: &str = "*.so";
        #[cfg(target_os = "macos")]
        let libname: &str = "*.dylib";
        #[cfg(target_os = "windows")]
        let libname: &str = "*.dll";

        let base = PathBuf::from(String::from(pluginpath));
        let absolute_path = base.join(libname);

        let mut id = PLUGIN_AREA_ID;

        let mut lowest = 0;
        let maxId = self.plugins.iter().enumerate().find_map(|r| {
            if *r.1 .0 > lowest {
                lowest = *r.1 .0;
            }
            return Some(lowest);
        });

        if maxId.is_some() {
            id = maxId.unwrap() + 1;
        }

        let plugins = glob(absolute_path.as_path().as_os_str().to_str().unwrap()).unwrap();
        for file in plugins {
            if file.is_ok() {
                let filename = file.unwrap();

                let loadResult = unsafe { self.LoadPlugin(filename.to_str().unwrap()) };

                if let Ok(loadedPlugin) = loadResult {
                    if !self.plugins.contains_key(&id) {
                        self.plugins.insert(id, Box::new(loadedPlugin));
                        id += 1;
                    }
                } else {
                    let ref err = loadResult.err().unwrap();
                    if !Error::DlOpenUnknown
                        .to_string()
                        .eq(err.to_string().as_str())
                    {
                        let path = Path::new(filename.as_os_str());
                        let file = path.file_name().unwrap().to_str().unwrap();

                        Common::Logging::Logger::Log::Dump(
                            "Plugin '{}' loading with error(s): {}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Error,
                            &[file, err.to_string().as_str()],
                        );
                    }
                }
            } else {
                Common::Logging::Logger::Log::Dump(
                    "Anything was wrong with the plugin: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    LevelFilter::Error,
                    &[file.err().unwrap().to_string().as_str()],
                );
            }
        }

        let result = !self.plugins.is_empty();
        if !result {
            Common::Logging::Logger::Log::Dump(
                "No plugins has been loaded ...",
                Common::Logging::LogConstants::LOGGERDEF,
                LevelFilter::Warn,
                &[],
            );
        }

        result
    }

    /*
     * This function is used to unload the plugins
     */
    #[named]
    pub(crate) fn UnloadPlugins(&mut self) -> bool {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("PluginManager::".to_string() + function_name!())],
        );

        let mut vec = Vec::default();
        for item in self.plugins.iter() {
            vec.push(*item.0);
        }

        for id in vec.iter() {
            unsafe {
                self.UnloadPlugin(*id);
            }
        }

        self.plugins.is_empty()
    }

    /*
     * This function is used to fetch the plugin
     */
    unsafe fn LoadPlugin<P: AsRef<OsStr>>(&mut self, filename: P) -> Result<PluginItem, Error> {
        type PluginCreate = fn() -> Box<dyn IPlugin>;
        let libresult = Library::new(filename.as_ref());
        let mut item = PluginItem::default();

        let mut result = libresult.is_ok();
        if result {
            let lib = libresult.unwrap();

            let constructorResult: Result<Symbol<PluginCreate>, Error> =
                lib.get("Instantiate".as_bytes());

            result = constructorResult.is_ok();
            if result {
                let constructor = constructorResult.unwrap();
                let boxed_raw = constructor();

                let pluginReference = Arc::new(boxed_raw);
                let reference =
                    pluginReference.as_ref().as_ref() as *const dyn IPlugin as *mut dyn IPlugin;
                if let Some(plugin) = reference.as_mut() {
                    result = plugin.on_load();
                }

                if result {
                    item.plugin = Some(pluginReference);
                    item.lib = Some(Arc::new(lib));
                } else {
                    return Err(Error::IncompatibleSize);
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

    /*
     * This function is used to unload the plugin
     */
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
                        result = plugin.on_unload();
                    }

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
