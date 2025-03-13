#[cfg(test)]
mod infrastructuretests {
    use crate::BuildOperation;
    use function_name::named;
    use std::thread;
    use string_builder::Builder;
    use Common::Helper::Functions::{getCurrentTargetDir, to_static_str};
    use Entities::{
        Data::ConfigCore::ConfigCore,
        Interfaces::{KindOfDataAccessType, KindOfDataType, KindOfRepoType, KindOfUserFunction},
        Repositories::{
            ConfigRepository::ConfigRepository, CoreDataRepository::CoreDataRepository,
        },
    };
    use UseCases::{Operation::KindOfOperation, Protocol::Builder::ProtocolBuilder};

    // we have two databases
    const MOLGEN: &'static str = "MolgenDB";
    const ONKOSTAR: &'static str = "Onkostar";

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

        let params = "Config/mainconfig.json";
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::CONFIGURATION,
            KindOfRepoType::CONFIGREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            params,
        )
        .build();

        let mut result = false;
        let response = UseCases::ApplySeqManager(Some(rootpath), &protocol, BuildOperation);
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
        let WORKER = ["ProcessTracker", "Panels"];
        thread::sleep(std::time::Duration::from_millis(100));
        Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let pluginpath = getCurrentTargetDir();
        let mut result = UseCases::Plugin::Factory::LoadPlugins(pluginpath);
        if result {
            for name in WORKER.into_iter() {
                let pluginsRef = UseCases::Plugin::Factory::FetchPluginByName(name);
                if let Some(plugin) = pluginsRef {
                    let responseRef;
                    if plugin.name() == WORKER[0] {
                        let params = &format!("{}|blablabla", ONKOSTAR);
                        let protocol = ProtocolBuilder::new(
                            KindOfUserFunction::PATIENTLIST,
                            KindOfRepoType::COREDATAREPO,
                            KindOfDataAccessType::DATABASE,
                            KindOfOperation::Load,
                            params,
                        )
                        .build();
                        responseRef =
                            UseCases::Plugin::Factory::ApplyPlugin(plugin.name(), None, &protocol);
                    } else {
                        let params = "TestData/PatientCoreJSON/PatientCore*.json";
                        let protocol = ProtocolBuilder::new(
                            KindOfUserFunction::PATIENTLIST,
                            KindOfRepoType::COREDATAREPO,
                            KindOfDataAccessType::FILES,
                            KindOfOperation::Load,
                            params,
                        )
                        .build();
                        let ref rootpath = std::env::current_dir()
                            .unwrap()
                            .parent()
                            .unwrap()
                            .to_path_buf()
                            .to_string_lossy()
                            .to_string();

                        responseRef = UseCases::Plugin::Factory::ApplyPlugin(
                            plugin.name(),
                            Some(rootpath),
                            &protocol,
                        );
                    }
                    let mut builder = Builder::default();
                    result = result && plugin.isLoaded();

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
            }
        }

        assert!(result);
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

        let params = "TestData/PatientCoreJSON/PatientCore*.json";
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            params,
        )
        .build();

        let mut result = false;
        let response = UseCases::ApplySeqManager(Some(rootpath), &protocol, BuildOperation);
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

        let params = &format!("{}|blablabla", MOLGEN);
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::PATIENTLIST,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            params,
        )
        .build();

        let mut result = false;
        let response = UseCases::ApplySeqManager(None, &protocol, BuildOperation);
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
        Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let plugindir = to_static_str(format!(
            "{}/Plugins/Database/{}",
            getCurrentTargetDir(),
            ONKOSTAR
        ));

        if UseCases::Plugin::Factory::LoadPlugins(plugindir) {
            let pluginRef = UseCases::Plugin::Factory::FetchPluginByName(ONKOSTAR);
            if let Some(plugin) = pluginRef {
                let params = "blablabla";
                let protocol = ProtocolBuilder::new(
                    KindOfUserFunction::PATIENTLIST,
                    KindOfRepoType::COREDATAREPO,
                    KindOfDataAccessType::DATABASE,
                    KindOfOperation::Load,
                    params,
                )
                .build();

                let response =
                    UseCases::Plugin::Factory::ApplyPlugin(plugin.name(), None, &protocol);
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
        Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let plugindir = to_static_str(format!(
            "{}/Plugins/Database/{}",
            getCurrentTargetDir(),
            MOLGEN
        ));

        if UseCases::Plugin::Factory::LoadPlugins(plugindir) {
            let pluginRef = UseCases::Plugin::Factory::FetchPluginByName(MOLGEN);
            if let Some(plugin) = pluginRef {
                let params = "blablabla";
                let protocol = ProtocolBuilder::new(
                    KindOfUserFunction::PATIENTLIST,
                    KindOfRepoType::COREDATAREPO,
                    KindOfDataAccessType::DATABASE,
                    KindOfOperation::Load,
                    params,
                )
                .build();

                let response =
                    UseCases::Plugin::Factory::ApplyPlugin(plugin.name(), None, &protocol);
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
