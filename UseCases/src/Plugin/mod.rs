use std::sync::Arc;

use libloading::Library;

use crate::Interfaces::IPlugin::IPlugin;

pub mod IdFactory;
pub mod PluginManager;

#[derive(Default, Clone)]
pub(crate) struct PluginItem {
    lib: Option<Arc<Library>>,
    plugin: Option<Arc<Box<dyn IPlugin>>>,
}

pub mod PluginManagerFactory {
    use std::sync::{Arc, Mutex, OnceLock};

    use crate::Interfaces::IPlugin::IPlugin;

    use super::PluginManager::PluginManager;

    pub const PLUGIN_AREA_ID: i64 = 0x00ffffff;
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
    pub fn LoadPlugins(pluginpath: &str) -> bool {
        let s = getInstance();
        let mut manager = s.inner.lock().unwrap();
        manager.LoadPlugins(pluginpath)
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn UnloadPlugins() -> bool {
        let s = getInstance();
        let mut manager = s.inner.lock().unwrap();
        manager.UnloadPlugins()
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn GetPlugin(name: &'static str) -> Option<Arc<Box<dyn IPlugin>>> {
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
            let clonedItem = item.clone();
            return clonedItem.plugin;
        }

        None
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
                (*r.0 < PLUGIN_AREA_ID) && r.1.plugin.as_ref().unwrap().name().eq(service)
            });
        } else {
            indexOption = manager.plugins.iter().find(|r| {
                (*r.0 >= PLUGIN_AREA_ID) && r.1.plugin.as_ref().unwrap().name().eq(service)
            });
        }

        if let Some(index) = indexOption {
            return Some(*index.0);
        }

        None
    }
}
