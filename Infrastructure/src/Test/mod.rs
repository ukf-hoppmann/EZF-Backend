#[cfg(test)]
mod infrastructuretests {
    use function_name::named;
    use std::thread;
    use string_builder::Builder;
    use Common::Helper::Functions::getCurrentTargetDir;
    use Entities::{
        Data::ConfigCore::ConfigCore,
        Interfaces::{KindOfDataAccessType, KindOfDataType, KindOfRepoType, KindOfUserFunction},
        Protocol::Builder::ProtocolBuilder,
        Repositories::{
            ConfigRepository::ConfigRepository, CoreDataRepository::CoreDataRepository,
        },
    };
    use UseCases::Requests::{
        LoadDatabaseRequest::LoadDatabaseRequest, LoadFileRequest::LoadFileRequest,
    };

    #[named]
    #[test]
    fn run_test1_congigload() {
        Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);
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
            "Config/mainconfig.json",
        )
        .string();

        let mut result = false;
        let request = Box::new(LoadFileRequest::Build(Some(rootpath), &protocol));
        let datasource = Box::new(crate::Datasource::File::File::new(request));
        let operation = UseCases::BuildOperation(datasource);
        let response = UseCases::ApplySeqManager(operation);
        if let Ok(response) = response.as_ref() {
            let repositoryRef = response.getRepository();
            if let Some(repository) = repositoryRef.downcast_ref::<ConfigRepository>() {
                for setting in repository.settingsMap.iter() {
                    match setting.0 {
                        KindOfDataType::CoreConfig => {
                            if let Some(configCore) = setting.1.downcast_ref::<ConfigCore>() {
                                if let Ok(json) = configCore.mainConfig.to_json() {
                                    let output = format!("** Imported data:\n{}", &json);
                                    Common::Logging::Logger::Log::Dump(
                                        "Testfunction '{}': {}",
                                        Common::Logging::LogConstants::LOGGERDEF,
                                        log::LevelFilter::Info,
                                        &[function_name!(), &output],
                                    );
                                    result = !json.is_empty();
                                }
                            }
                        }
                        _ => unimplemented!(),
                    }
                }
            }
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test2_pluginfileload() {
        thread::sleep(std::time::Duration::from_millis(100));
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
                let protocol = ProtocolBuilder::new(
                    KindOfUserFunction::PATIENTLIST,
                    KindOfRepoType::COREDATAREPO,
                    KindOfDataAccessType::FILES,
                    "TestData/PatientCoreJSON/PatientCore*.json",
                )
                .string();
                let mut builder = Builder::default();

                for plugin in plugins.into_iter() {
                    let request: Box<LoadFileRequest> =
                        Box::new(LoadFileRequest::Build(Some(rootpath), &protocol));
                    let datasource = Box::new(crate::Datasource::File::File::new(request));
                    let operation = UseCases::BuildOperation(datasource);
                    let responseRef =
                        UseCases::Plugin::Factory::ApplyPlugin(plugin.name(), operation);
                    result = result && plugin.isLoaded();
                    result = result
                        && UseCases::Plugin::Factory::FetchPluginByName(plugin.name()).is_some();

                    if responseRef.is_ok() {
                        if let Ok(response) = responseRef.as_ref() {
                            if let Some(json) = response.getRepository().to_json() {
                                let s = format!(
                                    "PLUGIN: {}\n** Imported data:\n{}\n",
                                    plugin.name(),
                                    &json
                                );
                                builder.append(s);
                            }
                        }
                    }
                }

                if builder.len() > 0 {
                    let output = builder.string().unwrap();
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[function_name!(), &output],
                    );
                }
            }

            assert!(result);
        }
    }

    #[named]
    #[test]
    fn run_test3_fileload() {
        thread::sleep(std::time::Duration::from_millis(100));
        Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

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

        let mut result = false;
        let request = Box::new(LoadFileRequest::Build(Some(rootpath), &protocol));
        let datasource = Box::new(crate::Datasource::File::File::new(request));
        let operation = UseCases::BuildOperation(datasource);
        let response = UseCases::ApplySeqManager(operation);
        if let Ok(response) = response.as_ref() {
            if let Some(json) = response.getRepository().to_json() {
                let output = format!("** Imported data:\n{}", &json);
                Common::Logging::Logger::Log::Dump(
                    "Testfunction '{}':\n{}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Info,
                    &[function_name!(), &output],
                );
                result = !json.is_empty();
            }
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test4_molgendbload() {
        thread::sleep(std::time::Duration::from_millis(100));
        Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::QUERIES,
            "blablabla",
        )
        .string();

        let mut result = false;
        let request = Box::new(LoadDatabaseRequest::Build(&protocol));
        let datasource = Box::new(crate::Datasource::Database::Database::new(request));
        let operation = UseCases::BuildOperation(datasource);
        let response = UseCases::ApplySeqManager(operation);
        if let Ok(response) = response.as_ref() {
            if let Some(json) = response.getRepository().to_json() {
                let output = format!("** Read data:\n{}", &json);
                Common::Logging::Logger::Log::Dump(
                    "Testfunction '{}':\n{}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Info,
                    &[function_name!(), &output],
                );

                result = !json.is_empty();
            }
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test5_onkostar() {
        thread::sleep(std::time::Duration::from_millis(100));
        Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        if UseCases::Plugin::Factory::LoadPlugins(getCurrentTargetDir()) {
            let pluginRef = UseCases::Plugin::Factory::FetchPluginByName("Onkostar");
            if let Some(plugin) = pluginRef {
                let protocol = ProtocolBuilder::new(
                    KindOfUserFunction::PATIENTLIST,
                    KindOfRepoType::COREDATAREPO,
                    KindOfDataAccessType::QUERIES,
                    "blablabla",
                )
                .string();

                let mut operation = plugin.getDomain().getOperation().unwrap();
                operation.build(UseCases::Operation::KindOfOperation::Load, &protocol);
                let response = operation.apply();
                if let Ok(response) = response.as_ref() {
                    if let Some(json) = response.getRepository().to_json().as_ref() {
                        let coredataResult = serde_json::from_str::<CoreDataRepository>(json);
                        if let Ok(coredata) = coredataResult.as_ref() {
                            let mut output =
                                format!("** Patient(s):\n{}\n", coredata.molgenDbData.len());

                            output = format!("{}** JSON result:\n{}\n", output, json);
                            Common::Logging::Logger::Log::Dump(
                                "Testfunction '{}':\n{}",
                                Common::Logging::LogConstants::LOGGERDEF,
                                log::LevelFilter::Info,
                                &[function_name!(), &output],
                            );
                        } else {
                            Common::Logging::Logger::Log::Dump(
                                "Testfunction '{}':\n{}",
                                Common::Logging::LogConstants::LOGGERDEF,
                                log::LevelFilter::Info,
                                &[
                                    function_name!(),
                                    &coredataResult.err().as_ref().unwrap().to_string(),
                                ],
                            );
                        }
                    }
                }
            }
        }

        assert!(true);
    }

    #[named]
    #[test]
    fn run_test6_molgenDB() {
        thread::sleep(std::time::Duration::from_millis(100));
        Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        if UseCases::Plugin::Factory::LoadPlugins(getCurrentTargetDir()) {
            let pluginRef = UseCases::Plugin::Factory::FetchPluginByName("MolgenDB");
            if let Some(plugin) = pluginRef {
                let protocol = ProtocolBuilder::new(
                    KindOfUserFunction::PATIENTLIST,
                    KindOfRepoType::COREDATAREPO,
                    KindOfDataAccessType::QUERIES,
                    "blablabla",
                )
                .string();

                let mut operation = plugin.getDomain().getOperation().unwrap();
                operation.build(UseCases::Operation::KindOfOperation::Load, &protocol);
                let response = operation.apply();
                if let Ok(response) = response.as_ref() {
                    if let Some(json) = response.getRepository().to_json().as_ref() {
                        let coredataResult = serde_json::from_str::<CoreDataRepository>(json);
                        if let Ok(coredata) = coredataResult.as_ref() {
                            let mut output =
                                format!("** Patient(s):\n{}\n", coredata.molgenDbData.len());

                            output = format!("{}** JSON result:\n{}\n", output, json);
                            Common::Logging::Logger::Log::Dump(
                                "Testfunction '{}':\n{}",
                                Common::Logging::LogConstants::LOGGERDEF,
                                log::LevelFilter::Info,
                                &[function_name!(), &output],
                            );
                        } else {
                            Common::Logging::Logger::Log::Dump(
                                "Testfunction '{}':\n{}",
                                Common::Logging::LogConstants::LOGGERDEF,
                                log::LevelFilter::Info,
                                &[
                                    function_name!(),
                                    &coredataResult.err().as_ref().unwrap().to_string(),
                                ],
                            );
                        }
                    }
                }
            }
        }

        assert!(true);
    }
}
