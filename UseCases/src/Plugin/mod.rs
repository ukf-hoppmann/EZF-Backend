//! This module provides a factory for managing plugins using a singleton pattern.
//!
//! # Overview
//!
//! The `Factory` module encapsulates the logic for loading, unloading, fetching, and applying plugins
//! in a thread-safe manner. It uses a singleton `PluginManager` protected by a `Mutex` to ensure
//! safe concurrent access. The module exposes several functions to interact with plugins by name or
//! to operate on all loaded plugins.
//!
//! # Key Components
//!
//! - **SingletonReader**: Internal struct holding a `Mutex<PluginManager>` to ensure only one instance
//!   of the plugin manager exists throughout the application.
//! - **getInstance**: Returns a reference to the singleton `SingletonReader`.
//! - **LoadPlugins**: Loads plugins from a specified path into the manager.
//! - **UnloadPlugins**: Unloads all currently loaded plugins.
//! - **FetchPluginByName**: Retrieves a mutable reference to a plugin by its name, if loaded.
//! - **FetchAllPlugins**: Retrieves mutable references to all loaded plugins.
//! - **ApplyPlugin**: Applies a function of a plugin by name, with specified parameters, and returns a response.
//! - **FindIdByName**: Finds the internal ID of a plugin by its name.
//! - **isPluginLoaded**: Checks if a plugin is loaded, and loads it if not already present.
//!
//! # Safety
//!
//! Some functions use `unsafe` code to cast references to mutable references with `'static` lifetime.
//! This is necessary due to the plugin storage and API requirements, but care must be taken to avoid
//! data races or undefined behavior.
//!
//! # Usage
//!
//! Use the provided functions to manage plugins in a thread-safe, singleton context. Ensure that
//! plugin implementations conform to the expected interfaces (`IPlugin`, `IOperation`, `IResponse`).
pub mod PluginManager;

/*
 * This struct represents the plugin manager factory
 */
pub mod Factory {
    use Common::Helper::Functions::getPluginRootDir;

    use super::PluginManager::PluginManager;
    use crate::{
        Interfaces::{IOperation::IOperation, IPlugin::IPlugin, IResponse::IResponse},
        Protocol::Builder::Protocol,
    };
    use std::{
        io::{Error, ErrorKind},
        sync::{Mutex, OnceLock},
    };

    pub type BuildOperationHandling = fn(Option<&str>, &Protocol) -> Box<dyn IOperation>;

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
    pub fn FetchPluginByName(pluginname: &'static str) -> Option<&'static mut dyn IPlugin> {
        let s = getInstance();
        let manager = s.inner.lock().unwrap();

        let itemRef = manager.plugins.iter().find_map(|(_, val)| {
            if val.plugin.as_ref().unwrap().name().eq(pluginname) {
                Some(val)
            } else {
                None
            }
        });

        if let Some(item) = itemRef {
            let pluginRef = item.plugin.as_ref().unwrap().as_ref().as_ref() as *const dyn IPlugin
                as *mut dyn IPlugin;
            if let Some(plugin) = unsafe { pluginRef.as_mut() } {
                return Some(plugin);
            }
        }

        None
    }

    /*
     * This function is used to fetch all the plugins
     */
    pub fn FetchAllPlugins() -> Option<Vec<&'static mut dyn IPlugin>> {
        let s = getInstance();
        let manager = s.inner.lock().unwrap();

        let mut plugins = Vec::default();
        for item in manager.plugins.iter() {
            let pluginRef = item.1.plugin.as_ref().unwrap().as_ref().as_ref() as *const dyn IPlugin
                as *mut dyn IPlugin;
            if let Some(plugin) = unsafe { pluginRef.as_mut() } {
                plugins.push(plugin);
            }
        }

        if !plugins.is_empty() {
            return Some(plugins);
        }

        None
    }

    pub fn ApplyPlugin(
        user: &str,
        pluginname: &'static str,
        path: Option<&str>,
        function: &str,
        params: &str,
    ) -> anyhow::Result<Box<dyn IResponse>> {
        if isPluginLoaded(pluginname, getPluginRootDir()) {
            let s = getInstance();
            let mut manager = s.inner.lock().unwrap();
            let itemRef = manager.plugins.iter_mut().find_map(|(_key, val)| {
                if val.plugin.as_ref().unwrap().name().eq(pluginname) {
                    Some(val)
                } else {
                    None
                }
            });

            if let Some(item) = itemRef {
                let pluginRef = item.plugin.as_ref().unwrap().as_ref().as_ref()
                    as *const dyn IPlugin as *mut dyn IPlugin;
                if let Some(plugin) = unsafe { pluginRef.as_mut() } {
                    let protocol = plugin.buildProtocol(function, params);
                    plugin.domainSetup(path, &protocol);
                    let responseResult = plugin.getDomain().apply(user);
                    if let Ok(response) = responseResult {
                        return Ok(response);
                    }
                }
            }
        }

        Err(Error::from(ErrorKind::PermissionDenied).into())
    }

    /*
     * This function is used to find the id by name
     */
    pub fn FindIdByName(pluginname: &'static str) -> Option<i64> {
        let s = getInstance();
        let manager = s.inner.lock().unwrap();

        let itemRef = manager.plugins.iter().find_map(|(key, val)| {
            if val.plugin.as_ref().unwrap().name().eq(pluginname) {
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

    pub fn isPluginLoaded(pluginname: &'static str, pluginpath: &'static str) -> bool {
        let mut loaded = FindIdByName(pluginname).is_some();
        if !loaded {
            loaded = LoadPlugins(pluginpath);
        }

        loaded
    }
}
