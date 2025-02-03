#[cfg(test)]
mod infrastructuretests {

    use Common::Helper::Functions::getCurrentTargetDir;
    use UseCases::{
        Plugin::Factory::{FetchAllPlugins, FetchPluginByName, LoadPlugins, UnloadPlugins},
        Requests::{LoadDatabaseRequest::LoadDatabaseRequest, LoadFileRequest::LoadFileRequest},
    };

    use crate::Datasource::File::File;

    #[test]
    fn load_plugins() {
        let pluginpath = getCurrentTargetDir();
        let mut result = LoadPlugins(pluginpath);
        if result {
            let pluginsRef = FetchAllPlugins();
            if let Some(plugins) = pluginsRef {
                for plugin in plugins.into_iter() {
                    let datasource = Box::new(File::new(Box::new(LoadFileRequest::Build(
                        "Patientlist|filename=test.json",
                    ))));
                    let operation = UseCases::CreateOperation(datasource);
                    plugin.domainSetup(operation);
                    let responseRef = plugin.getDomain().apply();
                    result = result && plugin.isLoaded();
                    result = result && responseRef.is_ok();
                    result = result && FetchPluginByName(plugin.name()).is_some();

                    if result {
                        if let Ok(response) = responseRef.as_ref() {
                            let data = response.getRepository().getData();

                            println!(
                                "Plugin: {}\nData from file: {:?}\n----------------------",
                                plugin.name(),
                                "" //data.as_ref().unwrap().as_ref()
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
        let datasource = Box::new(File::new(Box::new(LoadDatabaseRequest::Build(
            "Patientlist|sql=blablabla",
        ))));
        let operation = UseCases::CreateOperation(datasource);
        let mut domain = UseCases::SetupSeqManager(operation);
        if let Ok(response) = domain.apply().as_ref() {
            let data = response.getRepository().getData();
            println!(
                "Seqmanager\nData from database: {}",
                "" //data.as_ref().unwrap().as_ref()
            );
            return assert!(data.is_some());
        }

        assert!(false);
    }

    #[test]
    fn seqmanager_loadfromfile() {
        let datasource = Box::new(File::new(Box::new(LoadFileRequest::Build(
            "Patientlist|filename=test.json",
        ))));
        let operation = UseCases::CreateOperation(datasource);
        let mut domain = UseCases::SetupSeqManager(operation);
        if let Ok(response) = domain.apply().as_ref() {
            let data = response.getRepository().getData();
            println!(
                "Seqmanager\nData from file: {}",
                "" //data.as_ref().unwrap().as_ref()
            );
            return assert!(data.is_some());
        }

        assert!(false);
    }
}
