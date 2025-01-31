#[cfg(test)]
mod infrastructuretests {
    use Common::Helper::Functions::getCurrentTargetDir;
    use UseCases::Plugin::Factory::{
        FetchAllPlugins, FetchPluginByName, LoadPlugins, UnloadPlugins,
    };

    use crate::{
        Datasource::{Database::Database, File::File},
        Options::Loading::Loading,
    };

    #[test]
    fn load_plugins() {
        let pluginpath = getCurrentTargetDir();
        let mut result = LoadPlugins(pluginpath);
        if result {
            let pluginsRef = FetchAllPlugins();
            if let Some(plugins) = pluginsRef {
                for plugin in plugins.into_iter() {
                    let option = Box::new(Loading::default());
                    let datasource = Box::new(File::new(option));
                    let operation = UseCases::CreateOperation(datasource);
                    plugin.domainSetup(operation);
                    let responseRef = plugin.getDomain().apply();
                    result = result && plugin.isLoaded();
                    result = result && responseRef.is_ok();
                    result = result && FetchPluginByName(plugin.name()).is_some();

                    if result {
                        if let Ok(response) = responseRef.as_ref() {
                            println!(
                                "Plugin: {}\nData: {}\n----------------------",
                                plugin.name(),
                                response.to_string()
                            );
                        }
                    }
                }
            }
        }

        result = result && UnloadPlugins();

        assert!(result);
    }

    #[test]
    fn load_seqmanager_database() {
        let datasource = Box::new(Database::new(Box::new(Loading::default())));
        let operation = UseCases::CreateOperation(datasource);
        let mut domain = UseCases::SetupSeqManager(operation);
        if let Ok(response) = domain.apply().as_ref() {
            println!("Seqmanager\nData: {}", response.to_string());
            return assert!(true);
        }

        assert!(false);
    }

    #[test]
    fn seqmanager_loadfromfile() {
        let datasource = Box::new(File::new(Box::new(Loading::default())));
        let operation = UseCases::CreateOperation(datasource);
        let mut domain = UseCases::SetupSeqManager(operation);
        if let Ok(response) = domain.apply().as_ref() {
            println!("Seqmanager\nData: {}", response.to_string());
            return assert!(true);
        }

        assert!(false);
    }
}
