#[cfg(test)]
mod plugintests {
    /*
     * This function is used to test the load plugins
     */
    #[test]
    fn load_plugins() {
        let PLUGIN_NAMES = ["SampleTracking", "Panels"];
        let pluginpath = Common::Helper::Functions::getCurrentTargetDir();
        let mut result = crate::Plugin::Factory::LoadPlugins(pluginpath);
        if result {
            for name in PLUGIN_NAMES.iter() {
                let pluginRef = crate::Plugin::Factory::FetchPlugin(name);
                if let Some(plugin) = pluginRef {
                    result = result && plugin.isLoaded();
                    result = result && plugin.getDomain().apply();
                }
            }
        }

        result = result && crate::Plugin::Factory::UnloadPlugins();

        assert!(result);
    }

    /*
     * This function is used to test the fetch plugin
     */
    #[test]
    fn load_seqmanager() {
        let mut domain = crate::SetupSeqManager();
        assert!(domain.apply());
    }
}
