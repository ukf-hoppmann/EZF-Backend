#[cfg(test)]
mod plugintests {
    /*
     * This function is used to test the load plugins
     */
    #[test]
    fn load_plugins() {
        let PLUGIN_NAMES = ["SampleTracking", "Panels"];
        let pluginpath = Common::Helper::Functions::getCurrentTargetDir();
        let mut result = crate::Plugin::PluginManagerFactory::LoadPlugins(pluginpath);
        if result {
            for name in PLUGIN_NAMES.iter() {
                let pluginOption = crate::Plugin::PluginManagerFactory::FetchPlugin(name);
                if let Some(pluginRef) = pluginOption {
                    if let Some(plugin) = unsafe { pluginRef.as_mut() } {
                        result = result && plugin.isLoaded();
                        result = result && plugin.getDomain().apply();
                    }
                }
            }
        }

        result = result && crate::Plugin::PluginManagerFactory::UnloadPlugins();

        assert!(result);
    }
}
