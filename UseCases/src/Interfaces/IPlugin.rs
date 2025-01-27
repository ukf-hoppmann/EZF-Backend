use super::IDynamic::IDynamic;

pub trait IPlugin: IDynamic + Send + Sync {
    /// <summary>
    /// the plugins name
    /// </summary>
    fn name(&self) -> &'static str;
    /// A callback fired immediately after the plugin is loaded. Usually used
    /// for initialization.
    fn on_plugin_load(
        &self,
        id: i64,
        service: &'static str,
        pluginpath: &str,
        registration: bool,
    ) -> bool;
    /// A callback fired immediately before the plugin is unloaded. Use this if
    /// you need to do any cleanup.
    fn on_plugin_unload(&self, id: i64, registration: bool) -> bool;
}
