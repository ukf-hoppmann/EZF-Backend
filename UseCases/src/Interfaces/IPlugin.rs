use super::{IDomain::IDomain, IDynamic::IDynamic};

#[macro_export]
macro_rules! declare_plugin {
    ($constructor:path) => {
        #[no_mangle]
        pub fn Instantiate() -> Box<dyn IPlugin> {
            let constructor: fn() -> Box<dyn IPlugin> = $constructor;
            let plugin = constructor();
            plugin
        }
    };
}

pub trait IPlugin: IDynamic + Send + Sync {
    /// <summary>
    /// Verify if plugin has fully loaded
    /// </summary>
    fn isLoaded(&self) -> bool {
        false
    }
    /// <summary>
    /// the plugins name
    /// </summary>
    fn name(&self) -> &'static str;
    /// A callback fired immediately after the plugin is loaded. Usually used
    /// for initialization.
    fn on_plugin_load(&mut self) -> bool;
    /// A callback fired immediately before the plugin is unloaded. Use this if
    /// you need to do any cleanup.
    fn on_plugin_unload(&mut self) -> bool;
    /// <summary>
    /// Get the domain interface
    /// </summary>
    fn getDomain(&mut self) -> &mut dyn IDomain;
}
