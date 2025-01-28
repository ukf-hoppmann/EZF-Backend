extern crate glob;

use glob::glob;

use libloading::{Error, Library, Symbol};

use std::{any::Any, collections::HashMap, ffi::OsStr, path::PathBuf, sync::Arc};

use crate::Interfaces::{IDomain::IDomain, IDynamic::IDynamic};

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
pub struct Loader {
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

impl IDynamic for Loader {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

unsafe impl Send for Loader {}

unsafe impl Sync for Loader {}

impl Drop for Loader {
    fn drop(&mut self) {
        if !self.plugins.is_empty() {
            self.UnloadPlugins();
        }
    }
}

impl Loader {
    /// <summary>
    /// get the outputpath for archive backend results from a plugin
    /// </summary>
    fn PrepareForBackendResults(&mut self, id: i64) -> Option<PathBuf> {
        let result = self.plugins.contains_key(&id);
        if result {
            let itemOption = self.plugins.get(&id);
            if let Some(item) = itemOption {
                return item.plugin.as_ref().unwrap().PrepareForBackendResults(id);
            }
        }

        None
    }

    /// <summary>
    /// get the outputpath for archive extraction results from a plugin
    /// </summary>
    fn PrepareForExtractionResults(&mut self, id: i64, pizlist: &str) -> Option<PathBuf> {
        let result = self.plugins.contains_key(&id);
        if result {
            let itemOption = self.plugins.get(&id);
            if let Some(item) = itemOption {
                return item
                    .plugin
                    .as_ref()
                    .unwrap()
                    .PrepareForExtractionResults(id, pizlist);
            }
        }

        None
    }

    /// <summary>
    /// get the outputpath for archive transformation results from a plugin
    /// </summary>
    fn PrepareForTransformationResults(&mut self, id: i64, pizlist: &str) -> Option<PathBuf> {
        let result = self.plugins.contains_key(&id);
        if result {
            let itemOption = self.plugins.get(&id);
            if let Some(item) = itemOption {
                return item
                    .plugin
                    .as_ref()
                    .unwrap()
                    .PrepareForTransformationResults(id, pizlist);
            }
        }

        None
    }

    fn UnloadPlugin(&mut self, id: i64, registration: bool) -> bool {
        let mut result = self.plugins.contains_key(&id);
        if result {
            let pluginOption = self.plugins.remove(&id);
            result = pluginOption.is_some();
            if result {
                let item = pluginOption.unwrap();
                if item.lib.is_some() {
                    result = item.plugin.unwrap().on_plugin_unload(id, registration);
                    result = result && PluginFactory::RemovePlugin(id);

                    if result {
                        let lib = item.lib.unwrap();
                        drop(lib);
                    }
                }
            }
        }

        result
    }

    /// <summary>
    /// get statistics about errors and severities
    /// </summary>
    /// <param name="service">Service.</param>
    /// <returns>Json data to evaluate</returns>
    fn Statistics(&mut self, id: i64) -> Option<StaticsticObjects> {
        let result = self.plugins.contains_key(&id);
        if result {
            let itemOption = self.plugins.get(&id);
            if let Some(item) = itemOption {
                return item.plugin.as_ref().unwrap().Statistics(id);
            }
        }

        None
    }

    /// <summary>
    /// remove all diagnostic result files from the specified service plugin.
    /// </summary>
    /// <returns>True if it was ok</returns>
    fn RemoveAllResults(&mut self, id: i64) -> bool {
        let result = self.plugins.contains_key(&id);
        if result {
            let itemOption = self.plugins.get(&id);
            if let Some(item) = itemOption {
                return item.plugin.as_ref().unwrap().RemoveAllResults(id);
            }
        }

        result
    }

    /// <summary>
    /// Fetch the specified service.
    /// </summary>
    /// <returns>The fetch.</returns>
    /// <param name="service">Service.</param>
    fn Fetch(
        &mut self,
        id: i64,
        service: &'static str,
        registration: bool,
    ) -> Option<&mut dyn IPlugin> {
        if !self.plugins.contains_key(&id) {
            let pluginpath = self.pluginsPath.clone();

            if self.LoadPlugins(id, service, pluginpath.as_str(), registration) {
                Log::Dump(
                    "Loading plugin successfully done.",
                    Logging::LogConstants::LOGGERDEF,
                    LevelFilter::Info,
                    &[],
                );
            }
        }

        if self.plugins.contains_key(&id) {
            let itemOption =
                self.plugins
                    .iter()
                    .find_map(|(key, val)| if *key == id { Some(val) } else { None });
            if let Some(item) = itemOption {
                let plug = item.plugin.as_ref().unwrap();
                let pluginRef = plug.as_ref().as_ref() as *const dyn IPlugin as *mut dyn IPlugin;
                if let Some(plugin) = unsafe { pluginRef.as_mut() } {
                    return Some(plugin);
                }
            }
        }

        None
    }

    /// <summary>
    /// Set the path for plugin loading
    /// </summary>
    /// <param name="pluginsPath">Plugins path.</param>
    /// <param name="binaryPath">Binary folder.</param>
    fn SetPath(&mut self, pluginpath: &str) {
        self.pluginsPath = String::from(pluginpath);
    }
}

impl Loader {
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
    fn Fetch(
        &mut self,
        id: i64,
        service: &'static str,
        registration: bool,
    ) -> Option<&mut dyn IDomain> {
        if !self.plugins.contains_key(&id) {
            let pluginpath = self.pluginsPath.clone();

            if self.LoadPlugins(id, service, pluginpath.as_str(), registration) {
                Log::Dump(
                    "Loading plugin successfully done.",
                    Logging::LogConstants::LOGGERDEF,
                    LevelFilter::Info,
                    &[],
                );
            }
        }

        if self.plugins.contains_key(&id) {
            let itemOption =
                self.plugins
                    .iter()
                    .find_map(|(key, val)| if *key == id { Some(val) } else { None });
            if let Some(item) = itemOption {
                let plug = item.plugin.as_ref().unwrap();
                let pluginRef = plug.as_ref().as_ref() as *const dyn IPlugin as *mut dyn IPlugin;
                if let Some(plugin) = unsafe { pluginRef.as_mut() } {
                    return Some(plugin);
                }
            }
        }

        None
    }

    /// <summary>
    /// Loads the plugins.
    /// </summary>
    /// <returns><c>true</c>, if plugins was loaded, <c>false</c> otherwise.</returns>
    /// <param name="id">plugin id</param>
    /// <param name="service">service name of plugin</param>
    /// <param name="pluginsPath">Plugins path.</param>
    /// <param name="registration"registration flag</param>
    pub fn LoadPlugins(
        &mut self,
        id: i64,
        service: &'static str,
        pluginpath: &str,
        registration: bool,
    ) -> bool {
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

                loadResult = unsafe {
                    self.LoadPlugin(id, service, filename.to_str().unwrap(), registration)
                };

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
                            LevelFilter::Error,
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
        registration: bool,
    ) -> Result<PluginItem, Error> {
        type PluginCreate = fn() -> Box<dyn IPlugin>;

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
                let created = PluginFactory::CreatePluginId(id);

                if created {
                    let constructor = constructorResult.unwrap();
                    let boxed_raw = constructor();

                    let pluginReference = Arc::new(boxed_raw);

                    if service.eq(pluginReference.name()) {
                        result = pluginReference.on_plugin_load(
                            id,
                            service,
                            filepath.as_str(),
                            registration,
                        );

                        if !registration {
                            pluginReference.LaunchRestApi(id, service);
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

pub mod PluginLoaderFactory {
    use std::mem::MaybeUninit;
    use std::path::PathBuf;
    use std::sync::{Mutex, Once};

    use super::{Loader, PluginItem};

    use crate::Implementation::Communication::Web::Rest::StaticsticObjects;
    use crate::Interfaces::Plugin::ILoader::ILoader;

    pub static mut PLUGIN_ID: i64 = 0x00000000;
    pub const PLUGIN_START_ID: i64 = 0x00ffffff;
    pub const PLUGINFOLDER: &'static str = "PLUGINFOLDER";

    struct SingletonReader {
        inner: Mutex<Loader>,
    }

    /// .
    fn singleton() -> &'static SingletonReader {
        // Create an uninitialized static
        static mut SINGLETON: MaybeUninit<SingletonReader> = MaybeUninit::uninit();
        static ONCE: Once = Once::new();

        unsafe {
            ONCE.call_once(|| {
                // Make it
                let singleton = SingletonReader {
                    inner: Mutex::new(Loader::new()),
                };
                // Store it to the static var, i.e. initialize it
                SINGLETON.write(singleton);
            });

            // Now we give out a shared reference to the data, which is safe to use
            // concurrently.
            SINGLETON.assume_init_ref()
        }
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn SetPath(pluginpath: &str) {
        let s = singleton();
        let mut loader = s.inner.lock().unwrap();
        loader.SetPath(pluginpath);
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn LoadPlugin(
        id: i64,
        service: &'static str,
        pluginpath: &str,
        registration: bool,
    ) -> Option<Box<PluginItem>> {
        let s = singleton();
        let mut loader = s.inner.lock().unwrap();

        let result = loader.LoadPlugins(id, service, pluginpath, registration);
        if result {
            if loader.plugins.contains_key(&id) {
                let itemOption =
                    loader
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
    pub fn UnloadPlugin(id: i64, registration: bool) -> bool {
        let s = singleton();
        let mut loader = s.inner.lock().unwrap();

        loader.UnloadPlugin(id, registration)
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn Statistics(id: i64) -> Option<StaticsticObjects> {
        let s = singleton();
        let mut loader = s.inner.lock().unwrap();

        loader.Statistics(id)
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .    
    pub fn RemoveAllResults(id: i64) -> bool {
        let s = singleton();
        let mut loader = s.inner.lock().unwrap();

        loader.RemoveAllResults(id)
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn PrepareForBackendResults(id: i64) -> Option<PathBuf> {
        let s = singleton();
        let mut loader = s.inner.lock().unwrap();

        loader.PrepareForBackendResults(id)
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn PrepareForExtractionResults(id: i64, pizlist: &str) -> Option<PathBuf> {
        let s = singleton();
        let mut loader = s.inner.lock().unwrap();

        loader.PrepareForExtractionResults(id, pizlist)
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn PrepareForTransformationResults(id: i64, pizlist: &str) -> Option<PathBuf> {
        let s = singleton();
        let mut loader = s.inner.lock().unwrap();

        loader.PrepareForTransformationResults(id, pizlist)
    }

    /// .
    ///
    /// # Panics
    ///
    /// Panics if .
    pub fn FindName(id: i64) -> Option<&'static str> {
        let s = singleton();
        let loader = s.inner.lock().unwrap();

        if loader.plugins.contains_key(&id) {
            let itemOption =
                loader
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
        let s = singleton();
        let loader = s.inner.lock().unwrap();

        let indexOption;

        if registration {
            indexOption = loader.plugins.iter().find(|r| {
                (*r.0 < PLUGIN_START_ID) && r.1.plugin.as_ref().unwrap().name().eq(service)
            });
        } else {
            indexOption = loader.plugins.iter().find(|r| {
                (*r.0 >= PLUGIN_START_ID) && r.1.plugin.as_ref().unwrap().name().eq(service)
            });
        }

        if let Some(index) = indexOption {
            return Some(*index.0);
        }

        None
    }
}
