#[cfg(test)]
mod infrastructuretests {
    use std::thread;

    use function_name::named;
    use string_builder::Builder;
    use Common::Helper::Functions::getCurrentTargetDir;
    use Entities::{
        Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
        Protocol::Builder::ProtocolBuilder,
    };
    use UseCases::Requests::{
        LoadDatabaseRequest::LoadDatabaseRequest, LoadFileRequest::LoadFileRequest,
    };

    #[test]
    #[named]
    fn run_1_loadplugins() {
        Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);
        let pluginpath = getCurrentTargetDir();
        let mut result = UseCases::Plugin::Factory::LoadPlugins(pluginpath);
        if result {
            let pluginsRef = UseCases::Plugin::Factory::FetchAllPlugins();
            if let Some(plugins) = pluginsRef {
                let ref rootpath = std::env::current_dir()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .to_path_buf()
                    .to_string_lossy()
                    .to_string();
                let mut builder = Builder::default();
                let protocol = ProtocolBuilder::new(
                    KindOfUserFunction::PATIENTLIST,
                    KindOfRepoType::COREDATAREPO,
                    KindOfDataAccessType::FILES,
                    "TestData/PatientCoreJSON/PatientCore*.json",
                )
                .string();

                for plugin in plugins.into_iter() {
                    let datasource = Box::new(crate::Datasource::File::File::new(Box::new(
                        LoadFileRequest::Build(Some(rootpath), &protocol),
                    )));
                    let operation = UseCases::BuildOperation(datasource);
                    let responseRef =
                        UseCases::Plugin::Factory::ApplyPlugin(plugin.name(), operation);
                    result = result && plugin.isLoaded();
                    result = result && responseRef.is_ok();
                    result = result
                        && UseCases::Plugin::Factory::FetchPluginByName(plugin.name()).is_some();

                    if result {
                        if let Ok(response) = responseRef.as_ref() {
                            let data = response.getRepository().to_string();

                            let s = format!(
                                "PLUGIN: {} -> Data from file: {}\n",
                                plugin.name(),
                                data.as_ref().unwrap()
                            );
                            builder.append(s);
                        }
                    }
                }

                if builder.len() > 0 {
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[function_name!(), &builder.string().unwrap()],
                    );
                }
            }
        }

        result = result && UseCases::Plugin::Factory::UnloadPlugins();

        assert!(result);
    }

    #[test]
    #[named]
    fn run_2_loadfiles() {
        thread::sleep(std::time::Duration::from_millis(300));
        let ref rootpath = std::env::current_dir()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string_lossy()
            .to_string();

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::FILES,
            "TestData/PatientCoreJSON/PatientCore*.json",
        )
        .string();

        let datasource = Box::new(crate::Datasource::File::File::new(Box::new(
            LoadFileRequest::Build(Some(rootpath), &protocol),
        )));

        let operation = UseCases::BuildOperation(datasource);
        let response = UseCases::ApplySeqManager(operation);
        if let Ok(response) = response.as_ref() {
            let data = response.getRepository().to_string();
            let s = format!("Seqmanager -> Data from files: {}", data.as_ref().unwrap());
            Common::Logging::Logger::Log::Dump(
                "Testfunction '{}': {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Info,
                &[function_name!(), &s],
            );
            return assert!(data.is_some());
        }

        assert!(false);
    }

    #[test]
    #[named]
    fn run_3_loadconfig() {
        thread::sleep(std::time::Duration::from_millis(300));
        let ref rootpath = std::env::current_dir()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string_lossy()
            .to_string();

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::CONFIGURATION,
            KindOfRepoType::CONFIGREPO,
            KindOfDataAccessType::FILES,
            "Config/config.json",
        )
        .string();

        let datasource = Box::new(crate::Datasource::File::File::new(Box::new(
            LoadFileRequest::Build(Some(rootpath), &protocol),
        )));

        let operation = UseCases::BuildOperation(datasource);
        let response = UseCases::ApplySeqManager(operation);
        if let Ok(response) = response.as_ref() {
            let data = response.getRepository().to_string();
            let s = format!("Seqmanager -> Data from files: {}", data.as_ref().unwrap());
            Common::Logging::Logger::Log::Dump(
                "Testfunction '{}': {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Info,
                &[function_name!(), &s],
            );
            return assert!(data.is_some());
        }

        assert!(false);
    }

    #[test]
    #[named]
    fn run_4_loaddatabase() {
        thread::sleep(std::time::Duration::from_millis(1000));

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::TESTREPO,
            KindOfDataAccessType::QUERIES,
            "blablabla",
        )
        .string();

        let datasource = Box::new(crate::Datasource::Database::Database::new(Box::new(
            LoadDatabaseRequest::Build(&protocol),
        )));
        let operation = UseCases::BuildOperation(datasource);
        let response = UseCases::ApplySeqManager(operation);
        if let Ok(response) = response.as_ref() {
            let data = response.getRepository().to_string();
            let s = format!(
                "Seqmanager -> Data from database: {}",
                data.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "Testfunction '{}': {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Info,
                &[function_name!(), &s],
            );

            return assert!(data.is_some());
        }

        assert!(false);
    }
}
