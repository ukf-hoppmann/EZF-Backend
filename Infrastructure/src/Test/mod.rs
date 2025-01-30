#[cfg(test)]
mod infrastructuretests {
    use crate::Database::Database;

    #[test]
    fn load_plugins() {
        let PLUGIN_NAMES = ["SampleTracking", "Panels"];
        let pluginpath = Common::Helper::Functions::getCurrentTargetDir();
        let mut result = UseCases::Plugin::Factory::LoadPlugins(pluginpath);
        if result {
            for name in PLUGIN_NAMES.iter() {
                let pluginRef = UseCases::Plugin::Factory::FetchPlugin(name);
                if let Some(plugin) = pluginRef {
                    result = result && plugin.isLoaded();
                    result = result && plugin.getDomain().apply();
                }
            }
        }

        result = result && UseCases::Plugin::Factory::UnloadPlugins();

        assert!(result);
    }

    /*
     * This function is used to test the fetch plugin
     */
    #[test]
    fn load_seqmanager() {
        let operation = UseCases::SetupLoad(Box::new(Database::new()));
        let mut domain = UseCases::SetupSeqManager(operation);
        assert!(domain.apply());
    }
}
