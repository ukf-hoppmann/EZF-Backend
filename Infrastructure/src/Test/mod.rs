#[cfg(test)]
mod infrastructuretests {

    use Common::Helper::Functions::getCurrentTargetDir;
    use UseCases::{
        Plugin::Factory::{FetchAllPlugins, FetchPluginByName, LoadPlugins, UnloadPlugins},
        Requests::{LoadDatabaseRequest::LoadDatabaseRequest, LoadFileRequest::LoadFileRequest},
    };

    #[test]
    fn load_plugins() {
        let pluginpath = getCurrentTargetDir();
        let mut result = LoadPlugins(pluginpath);
        if result {
            let pluginsRef = FetchAllPlugins();
            if let Some(plugins) = pluginsRef {
                let ref rootpath = std::env::current_dir()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .to_path_buf()
                    .to_string_lossy()
                    .to_string();
                for plugin in plugins.into_iter() {
                    let datasource = Box::new(crate::Datasource::File::File::new(Box::new(LoadFileRequest::Build(
                        Some(rootpath),
                        "Patientlist|CoreDataRepo|files=TestData/PatientCoreJSON/PatientCore*.json",
                    ))));
                    let operation = UseCases::BuildOperation(datasource);
                    let responseRef =
                        UseCases::Plugin::Factory::ApplyPlugin(plugin.name(), operation);
                    result = result && plugin.isLoaded();
                    result = result && responseRef.is_ok();
                    result = result && FetchPluginByName(plugin.name()).is_some();

                    if result {
                        if let Ok(response) = responseRef.as_ref() {
                            let data = response.getRepository().to_string();

                            println!(
                                "Plugin: {}\nData from file: {}\n----------------------",
                                plugin.name(),
                                data.as_ref().unwrap()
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
        let datasource = Box::new(crate::Datasource::Database::Database::new(Box::new(
            LoadDatabaseRequest::Build("Patientlist|DummyRepo|sql=blablabla"),
        )));
        let operation = UseCases::BuildOperation(datasource);
        let response = UseCases::ApplySeqManager(operation);
        if let Ok(response) = response.as_ref() {
            let data = response.getRepository().to_string();
            println!("Seqmanager\nData from database: {}", data.as_ref().unwrap());
            return assert!(data.is_some());
        }

        assert!(false);
    }

    #[test]
    fn seqmanager_loadfromfile() {
        let ref rootpath = std::env::current_dir()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string_lossy()
            .to_string();

        let datasource = Box::new(crate::Datasource::File::File::new(Box::new(
            LoadFileRequest::Build(
                Some(rootpath),
                "Patientlist|CoreDataRepo|files=TestData/PatientCoreJSON/PatientCore*.json",
            ),
        )));
        
        let operation = UseCases::BuildOperation(datasource);
        let response = UseCases::ApplySeqManager(operation);
        if let Ok(response) = response.as_ref() {
            let data = response.getRepository().to_string();
            println!("Seqmanager\nData from file: {}", data.as_ref().unwrap());
            return assert!(data.is_some());
        }

        assert!(false);
    }
}
