#[cfg(test)]
mod plugintests {
    /*
     * This function is used to test the loading of the SampleTracking plugin
     */
    #[test]
    fn load_sampletracking_plugin() {
        const NAME: &'static str = "SampleTracking";
        let pluginpath = Common::Helper::Functions::getCurrentTargetDir();
        let mut result = crate::Plugin::PluginManagerFactory::LoadPlugins(pluginpath);
        if result {
            let pluginOption = crate::Plugin::PluginManagerFactory::FetchPlugin(NAME);
            if let Some(pluginRef) = pluginOption {
                if let Some(plugin) = unsafe { pluginRef.as_mut() } {
                    result = plugin.isLoaded();
                    result = result && plugin.getDomain().apply();
                }
            }
        }

        assert!(result);
    }

    /*
     * This function is used to test the loading of the Panels plugin
     */
    #[test]
    fn load_panels_plugin() {
        const NAME: &'static str = "Panels";
        let pluginpath = Common::Helper::Functions::getCurrentTargetDir();
        let mut result = crate::Plugin::PluginManagerFactory::LoadPlugins(pluginpath);
        if result {
            let pluginOption = crate::Plugin::PluginManagerFactory::FetchPlugin(NAME);
            if let Some(pluginRef) = pluginOption {
                if let Some(plugin) = unsafe { pluginRef.as_mut() } {
                    result = plugin.isLoaded();
                    result = result && plugin.getDomain().apply();
                }
            }
        }

        assert!(result);
    }

    /*
     * This function is used to test the loading of the SampleTracking plugin
     */
    #[test]
    fn unload_plugins() {
        let result = crate::Plugin::PluginManagerFactory::UnloadPlugins();
        assert!(result);
    }
}
