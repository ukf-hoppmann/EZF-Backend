#[cfg(test)]
mod infrastructuretests {
    use crate::{
        BuildOperationHandler,
        Datasource::{KindOfDatabase, QueryType, WriteToDBType},
    };
    use base64::{engine::general_purpose, Engine};
    use function_name::named;
    use string_builder::Builder;
    use Common::Helper::Functions::{
        getHomeDir, getPluginRootDir, readfiletostring, writefilefromstring,
    };
    use Entities::{
        Data::{ConfigCore::ConfigCore, FormData::Form, ProcessCore::Process},
        Interfaces::{
            IData::IData, KindOfDataAccessType, KindOfDataType, KindOfRepoType, KindOfUserFunction,
        },
        Repositories::ConfigRepository::ConfigRepository,
    };
    use UseCases::{Operation::KindOfOperation, Protocol::Builder::ProtocolBuilder};

    const TEST_PAT_ID: &'static str = "30BA693B-DDB3-475B-851B-64D54AA206C8";
    const TEST_PROC_ID: &'static str = "d6b56bf9-42a0-4da0-a336-7dcf129c26de";
    const TEST_FORM_ID: &'static str = "812ab2a0-3cfa-4e68-8613-c76aa5079764";
    const TEST_PVAL_ID: &'static str = "31DF6543-059F-4B13-A358-5A1D367A7CEE";

    #[named]
    #[test]
    fn run_test1_congigload() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);
        let params = format!("deployment/{}", crate::Datasource::PLUGIN_CONFIGFILE);
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::CONFIGURATION,
            KindOfRepoType::CONFIGREPO,
            KindOfDataAccessType::FILES,
            KindOfOperation::Load,
            &params,
        )
        .build();

        let mut result = false;
        let response =
            UseCases::ApplyPatientManager(Some(getHomeDir()), &protocol, BuildOperationHandler);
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
                                }
                                result = true;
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
    fn run_test2_pluginload() {
        let WORKER = ["ProcessTracker"];
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let pluginpath = getPluginRootDir();
        let mut result = UseCases::Plugin::Factory::LoadPlugins(pluginpath);
        if result {
            for name in WORKER.into_iter() {
                let pluginsRef = UseCases::Plugin::Factory::FetchPluginByName(name);
                if let Some(plugin) = pluginsRef {
                    let responseRef;
                    if plugin.name() == WORKER[0] {
                        let params = format!(
                            "{}|{}",
                            KindOfDatabase::MolgenDB.to_string(),
                            QueryType::QueryPatientListResultData.to_string()
                        );
                        responseRef = UseCases::Plugin::Factory::ApplyPlugin(
                            plugin.name(),
                            None,
                            &UseCases::Protocol::GeneralFuncton::GetPatientListFromDatabase
                                .to_string(),
                            &params,
                        );
                    } else {
                        let params = "TestData/PatientCoreJSON/PatientCore*.json".to_string();
                        responseRef = UseCases::Plugin::Factory::ApplyPlugin(
                            plugin.name(),
                            Some(getHomeDir()),
                            &UseCases::Protocol::GeneralFuncton::GetPatientListFromFiles
                                .to_string(),
                            &params,
                        );
                    }
                    let mut builder = Builder::default();
                    result = result && plugin.isLoaded();

                    if responseRef.is_ok() {
                        if let Ok(response) = responseRef.as_ref() {
                            if let Ok(json) = response.getRepository().to_json(false) {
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
    fn run_test3_seqmanager_fileload() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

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
        let response =
            UseCases::ApplyPatientManager(Some(getHomeDir()), &protocol, BuildOperationHandler);
        if let Ok(response) = response.as_ref() {
            if let Ok(json) = response.getRepository().to_json(false) {
                let output = format!("** Imported data:\n{}", &json);
                Common::Logging::Logger::Log::Dump(
                    "Testfunction '{}':\n{}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Info,
                    &[function_name!(), &output],
                );
            }
            result = true;
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test4_seqmanager_processlisttemplates() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::PROCESSLISTTEMPLATES,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!("{}|*", KindOfDatabase::MolgenDB.to_string()),
        )
        .build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
        if let Ok(response) = response.as_ref() {
            if let Ok(json) = response.getRepository().to_json(true) {
                let patientResult = serde_json::from_str::<Vec<Process>>(&json);
                if let Ok(processes) = patientResult.as_ref() {
                    let mut output = format!("** Patient(s):\n{}\n", processes.len());

                    let o = serde_json::to_string::<Vec<Process>>(&processes).unwrap();

                    output = format!("{}** JSON result:\n{}\n", output, &o);
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[function_name!(), &output],
                    );

                    let o = serde_json::to_string_pretty::<Vec<Process>>(&processes).unwrap();

                    let _ = writefilefromstring(&format!("{}/processtemplate.json", "/tmp"), &o);
                } else {
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[
                            function_name!(),
                            &patientResult.err().as_ref().unwrap().to_string(),
                        ],
                    );
                }
            }

            result = true;
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test5_seqmanager_processlistbypatientid() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::PROCESSLISTBYPATIENTID,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), TEST_PAT_ID),
        )
        .build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
        if let Ok(response) = response.as_ref() {
            if let Ok(json) = response.getRepository().to_json(true) {
                let patientResult = serde_json::from_str::<Vec<Process>>(&json);
                if let Ok(processes) = patientResult.as_ref() {
                    let mut output = format!("** Patient(s):\n{}\n", processes.len());

                    let o = serde_json::to_string::<Vec<Process>>(&processes).unwrap();

                    output = format!("{}** JSON result:\n{}\n", output, &o);
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[function_name!(), &output],
                    );

                    let o = serde_json::to_string_pretty::<Vec<Process>>(&processes).unwrap();

                    let _ =
                        writefilefromstring(&format!("{}/processlistbypatientid.json", "/tmp"), &o);
                } else {
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[
                            function_name!(),
                            &patientResult.err().as_ref().unwrap().to_string(),
                        ],
                    );
                }
            }

            result = true;
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test6_seqmanager_formlistbyprocessid() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::FORMLISTBYPROCESSID,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!(
                "{}|{}",
                KindOfDatabase::MolgenDB.to_string(),
                format!(
                    "*;{}:{}", // Patient Id; Process Id
                    TEST_PROC_ID,
                    QueryType::QueryFormListResultData.to_string(),
                )
            ),
        )
        .build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
        if let Ok(response) = response.as_ref() {
            if let Ok(json) = response.getRepository().to_json(true) {
                let processResult = serde_json::from_str::<Vec<Process>>(&json);
                if let Ok(processes) = processResult.as_ref() {
                    let mut output = format!("** Process(es):\n{}\n", processes.len());

                    if !processes.is_empty() {
                        output = format!(
                            "{}** JSON result:\n{}\n",
                            output,
                            processes[0].to_json().unwrap()
                        );
                        Common::Logging::Logger::Log::Dump(
                            "Testfunction '{}':\n{}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[function_name!(), &output],
                        );

                        let s = serde_json::to_string_pretty(&processes[0]);
                        if let Ok(data) = s {
                            let _ = writefilefromstring(
                                &format!("{}/formlistbyprocessId.json", "/tmp"),
                                &data,
                            );
                        }
                    }
                } else {
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[
                            function_name!(),
                            &processResult.err().as_ref().unwrap().to_string(),
                        ],
                    );
                }
            }

            result = true;
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test7_seqmanager_formfieldsbyformid() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::FORMFIELDSBYFORMID,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!(
                "{}|{}",
                KindOfDatabase::MolgenDB.to_string(),
                format!(
                    "{};{};{}:{}:{}", // Patient Id;Process Id;Form Id
                    TEST_PAT_ID,
                    TEST_PROC_ID,
                    TEST_FORM_ID,
                    QueryType::QueryFormListResultData.to_string(),
                    QueryType::QueryFieldListResultData.to_string()
                )
            ),
        )
        .build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
        if let Ok(response) = response.as_ref() {
            if let Ok(json) = response.getRepository().to_json(true) {
                let formsResult = serde_json::from_str::<Vec<Form>>(&json);
                if let Ok(forms) = formsResult.as_ref() {
                    let mut output = format!("** Forms(s):\n{}\n", forms.len());

                    output = format!(
                        "{}** JSON result:\n{}\n",
                        output,
                        forms[0].to_json().unwrap()
                    );
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[function_name!(), &output],
                    );

                    let s = serde_json::to_string_pretty(&forms[0]);
                    if let Ok(data) = s {
                        let _ = writefilefromstring(
                            &format!("{}/formfieldsbyformId.json", "/tmp"),
                            &data,
                        );
                    }
                } else {
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[
                            function_name!(),
                            &formsResult.err().as_ref().unwrap().to_string(),
                        ],
                    );
                }
            }

            result = true;
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test8_seqmanager_saveformbypatient() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let json = readfiletostring(&format!(
            "{}/d6b56bf9-42a0-4da0-a336-7dcf129c26de_response_1744037738899.json",
            "/tmp"
        ))
        .unwrap();

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::FORMBYPATIENTID,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Save,
            &format!(
                "{}|{}",
                KindOfDatabase::MolgenDB.to_string(),
                format!(
                    "{};{};{};{}:{}:{}:{}", //Process Value Id;Patient Id;Process Id
                    TEST_PVAL_ID,
                    TEST_PAT_ID,
                    TEST_PROC_ID,
                    general_purpose::STANDARD.encode(&json),
                    WriteToDBType::InsertProcessValues.to_string(),
                    WriteToDBType::UpdateProcessValues.to_string(),
                    WriteToDBType::InsertOrUpdateFormValues.to_string(),
                )
            ),
        )
        .build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
        if let Ok(response) = response.as_ref() {
            if let Ok(json) = response.getRepository().to_json(true) {
                let resultData = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
                if let Ok(result) = resultData.as_ref() {
                    let output = format!("** JSON result:\n{}\n", result.to_json().unwrap());
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[function_name!(), &output],
                    );

                    let s = serde_json::to_string_pretty(&result);
                    if let Ok(data) = s {
                        let _ = writefilefromstring(
                            &format!("{}/saveformbypatient.json", "/tmp"),
                            &data,
                        );
                    }
                } else {
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[
                            function_name!(),
                            &resultData.err().as_ref().unwrap().to_string(),
                        ],
                    );
                }
            }

            result = true;
        }

        assert!(result);
    }
}
