use crate::Interfaces::IPlugin::IPlugin;
use libloading::Library;
use std::sync::Arc;
pub mod PluginManager;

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
    plugin: Option<Arc<Box<dyn IPlugin>>>,
}

/*
 * This struct represents the plugin manager factory
 */
pub mod PluginManagerFactory {
    use super::PluginManager::PluginManager;
    use crate::Interfaces::IPlugin::IPlugin;
    use std::sync::{Mutex, OnceLock};

    /*
     * This constant represents the plugin area id
     */
    pub const PLUGIN_AREA_ID: i64 = 0x00ffffff;
    /*
     * This constant represents the plugin folder
     */
    pub const PLUGINFOLDER: &'static str = "PLUGINFOLDER";

    /*
     * This struct represents the singleton reader
     */
    struct SingletonReader {
        /*
         * This field represents the inner
         */
        inner: Mutex<PluginManager>,
    }

    /*
     * This function returns the instance
     */
    fn getInstance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(PluginManager::new()),
        })
    }

    /*
     * This function is used to load the plugins
     */
    pub fn LoadPlugins(pluginpath: &'static str) -> bool {
        let s = getInstance();
        let mut manager = s.inner.lock().unwrap();
        manager.LoadPlugins(pluginpath)
    }

    /*
     * This function is used to unload the plugins
     */
    pub fn UnloadPlugins() -> bool {
        let s = getInstance();
        let mut manager = s.inner.lock().unwrap();
        manager.UnloadPlugins()
    }

    /*
     * This function is used to fetch the plugin
     */
    pub fn FetchPlugin(name: &'static str) -> Option<*mut dyn IPlugin> {
        let s = getInstance();
        let manager = s.inner.lock().unwrap();

        let itemRef = manager.plugins.iter().find_map(|(_key, val)| {
            if val.plugin.as_ref().unwrap().name().eq(name) {
                Some(val)
            } else {
                None
            }
        });

        if let Some(item) = itemRef {
            let plugin = item.plugin.as_ref().unwrap().as_ref().as_ref() as *const dyn IPlugin
                as *mut dyn IPlugin;
            return Some(plugin);
        }

        None
    }

    /*
     * This function is used to find the id by name
     */
    pub fn FindIdByName(name: &'static str) -> Option<i64> {
        let s = getInstance();
        let manager = s.inner.lock().unwrap();

        let itemRef = manager.plugins.iter().find_map(|(key, val)| {
            if val.plugin.as_ref().unwrap().name().eq(name) {
                Some(key)
            } else {
                None
            }
        });

        if let Some(item) = itemRef {
            return Some(*item);
        }

        None
    }
}
