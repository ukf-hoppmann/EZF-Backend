/// # Infrastructure Tests Module
///
/// This module contains integration tests for the EZF-Backend Infrastructure layer.
/// The tests cover various aspects of the system including configuration loading,
/// plugin management, and sequential manager operations.
///
/// ## Test Constants
///
/// The following UUIDs are used across tests:
/// - `TEST_PAT_ID`: Patient identifier
/// - `TEST_PROC_ID`: Process identifier
/// - `TEST_FORM_ID`: Form identifier
/// - `TEST_PVAL_ID`: Process value identifier
/// - `USER_IDENT`: Test user identifier (`"test_generator"`)
///
/// ## Tests
///
/// ### `run_test1_congigload`
/// Verifies that the configuration can be successfully loaded from the deployment
/// configuration file. Validates that a [`ConfigRepository`] is returned containing
/// a valid [`ConfigCore`] that can be serialized to JSON.
///
/// ### `run_test2_pluginload`
/// Tests the plugin loading mechanism for the `ProcessTracker` plugin.
/// Verifies that:
/// - Plugins can be loaded from the plugin root directory
/// - The `ProcessTracker` plugin queries patient identifier list from the database
/// - Results can be serialized to JSON
///
/// ### `run_test3_seqmanager_fileload`
/// Tests the sequential manager's ability to load patient data from JSON files
/// matching the pattern `TestData/PatientCoreJSON/PatientCore*.json`.
/// Validates that the repository is populated and serializable.
///
/// ### `run_test4_seqmanager_processlisttemplates`
/// Tests retrieval of process list templates from the database ([`KindOfDatabase::MolgenDB`]).
/// Validates that results can be deserialized into a [`Vec<Process>`] and writes
/// the pretty-printed output to `/tmp/processtemplate.json`.
///
/// ### `run_test5_seqmanager_processlistbypatientid`
/// Tests retrieval of process list filtered by patient ID ([`TEST_PAT_ID`]).
/// Validates deserialization into [`Vec<Process>`] and writes output to
/// `/tmp/processlistbypatientid.json`.
///
/// ### `run_test6_seqmanager_formlistbyprocessid`
/// Tests retrieval of form list filtered by process ID using [`TEST_PVAL_ID`].
/// Uses [`QueryType::QueryFormListByProcessIdResultData`] for the query.
/// Results are written to `/tmp/formlistbyprocessId.json`.
///
/// ### `run_test7_seqmanager_formfieldsbyformid`
/// Tests retrieval of form fields for a specific form ([`TEST_FORM_ID`]).
/// Combines [`QueryType::QueryFormListByProcessIdResultData`] and
/// [`QueryType::QueryFieldListResultData`] queries.
/// Results are written to `/tmp/formfieldsbyformId.json`.
///
/// ### `run_test8_seqmanager_saveformbypatient`
/// Tests persisting form data for a patient. Reads input JSON from a file in `/tmp`,
/// Base64-encodes the payload, and submits it using multiple [`WriteToDBType`] operations
/// covering both insert and update scenarios for process values, form values, and
/// form-form values. Results are written to `/tmp/saveformbypatient.json`.
#[cfg(test)]
mod infrastructuretests {
    use crate::{ BuildOperationHandler, Datasource::{ KindOfDatabase, QueryType, WriteToDBType } };
    use base64::{ engine::general_purpose, Engine };
    use function_name::named;
    use Common::Helper::Functions::{
        getHomeDir,
        getPluginRootDir,
        readfiletostring,
        writefilefromstring,
    };
    use Entities::{
        Data::{ ConfigCore::ConfigCore, FormCore::Form, ProcessCore::Process },
        Interfaces::{
            IData::IData,
            KindOfDataAccessType,
            KindOfDataType,
            KindOfRepoType,
            KindOfUserFunction,
        },
        Repositories::ConfigRepository::ConfigRepository,
    };
    use UseCases::{ Operation::KindOfOperation, Protocol::Builder::ProtocolBuilder };

    const TEST_PAT_ID: &'static str = "F9B93B88-24CB-4818-99A5-0AB28E40B44F";
    const TEST_PROC_ID: &'static str = "62443faf-f386-4de5-a149-061a28c54c47";
    const TEST_FORM_ID: &'static str = "8f8894da-aba3-42c2-8902-ccf2b7338e34";
    const TEST_PVAL_ID: &'static str = "63DC79AD-5801-486A-9319-1396492A71FD";

    const USER_IDENT: &'static str = "test_generator";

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
            &params
        ).build();

        let mut result = false;

        let response = UseCases::ApplyPatientManager(
            USER_IDENT,
            "",
            Some(getHomeDir()),
            &protocol,
            BuildOperationHandler
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                let repositoryRef = response.getRepository();
                if let Some(repository) = repositoryRef.downcast_ref::<ConfigRepository>() {
                    for setting in repository.settingsMap.iter() {
                        match setting.0 {
                            KindOfDataType::ConfigCore => {
                                if let Some(configCore) = setting.1.downcast_ref::<ConfigCore>() {
                                    if let Ok(json) = configCore.mainConfig.to_json() {
                                        let output = format!("** Imported data:\n{}", &json);
                                        Common::Logging::Logger::Log::Dump(
                                            "Testfunction '{}': {}",
                                            Common::Logging::LogConstants::LOGGERDEF,
                                            log::LevelFilter::Info,
                                            &[function_name!(), &output]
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
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test2_pluginload() {
        let WORKER = ["ProcessTracker"];
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let pluginpath = getPluginRootDir();
        let mut result = UseCases::Plugin::Factory::load_plugins(&pluginpath).is_ok();
        if result {
            for name in WORKER.into_iter() {
                let _ = UseCases::Plugin::Factory::with_plugin_by_name(name, |plugin| {
                    if plugin.isLoaded() {
                        let responseRef;
                        if plugin.name() == WORKER[0] {
                            let params = format!(
                                "{}|{}",
                                KindOfDatabase::MolgenDB.to_string(),
                                QueryType::QueryPatientIdentifierListResultData.to_string()
                            );
                            responseRef = UseCases::Plugin::Factory::apply_plugin(
                                USER_IDENT,
                                &plugin.name(),
                                None,
                                &UseCases::Protocol::GeneralFuncton::GetPatientListFromDatabase.to_string(),
                                &params
                            );
                        } else {
                            let params = "TestData/PatientCoreJSON/PatientCore*.json".to_string();
                            responseRef = UseCases::Plugin::Factory::apply_plugin(
                                USER_IDENT,
                                &plugin.name(),
                                Some(getHomeDir()),
                                &UseCases::Protocol::GeneralFuncton::GetPatientListFromFiles.to_string(),
                                &params
                            );
                        }
                        let mut builder = String::new();
                        result = result && plugin.isLoaded();

                        if responseRef.is_ok() {
                            if let Ok(response) = responseRef.as_ref() {
                                if response.hasRepository() {
                                    if let Ok(json) = response.getRepository().to_json(false) {
                                        let s = format!(
                                            "PLUGIN: {}\n** Imported data:\n{}\n",
                                            plugin.name(),
                                            &json
                                        );
                                        builder.push_str(&s);
                                    }
                                }
                            }
                        }

                        if !builder.is_empty() {
                            let output = builder;
                            Common::Logging::Logger::Log::Dump(
                                "Testfunction '{}':\n{}",
                                Common::Logging::LogConstants::LOGGERDEF,
                                log::LevelFilter::Info,
                                &[function_name!(), &output]
                            );
                        }
                    }
                });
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
            params
        ).build();

        let mut result = false;

        let response = UseCases::ApplyPatientManager(
            USER_IDENT,
            "",
            Some(getHomeDir()),
            &protocol,
            BuildOperationHandler
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(false) {
                    let output = format!("** Imported data:\n{}", &json);
                    Common::Logging::Logger::Log::Dump(
                        "Testfunction '{}':\n{}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[function_name!(), &output]
                    );

                    result = true;
                }
            }
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test4_seqmanager_processlisttemplates() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let database = KindOfDatabase::MolgenDB.to_string();
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::PROCESSLISTTEMPLATES,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!("{}|*", database)
        ).build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(
            USER_IDENT,
            &database,
            None,
            &protocol,
            BuildOperationHandler
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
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
                            &[function_name!(), &output]
                        );

                        let o = serde_json::to_string_pretty::<Vec<Process>>(&processes).unwrap();

                        let _ = writefilefromstring(
                            &format!("{}/processtemplate.json", "/tmp"),
                            &o
                        );
                    } else {
                        Common::Logging::Logger::Log::Dump(
                            "Testfunction '{}':\n{}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[function_name!(), &patientResult.err().as_ref().unwrap().to_string()]
                        );
                    }
                    result = true;
                }
            }
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test5_seqmanager_processlistbypatientid() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let database = KindOfDatabase::MolgenDB.to_string();
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::PROCESSLISTBYPATIENTID,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!("{}|{}", database, TEST_PAT_ID)
        ).build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(
            USER_IDENT,
            &database,
            None,
            &protocol,
            BuildOperationHandler
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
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
                            &[function_name!(), &output]
                        );

                        let o = serde_json::to_string_pretty::<Vec<Process>>(&processes).unwrap();

                        let _ = writefilefromstring(
                            &format!("{}/processlistbypatientid.json", "/tmp"),
                            &o
                        );
                    } else {
                        Common::Logging::Logger::Log::Dump(
                            "Testfunction '{}':\n{}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[function_name!(), &patientResult.err().as_ref().unwrap().to_string()]
                        );
                    }

                    result = true;
                }
            }
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test6_seqmanager_formlistbyprocessid() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let database = KindOfDatabase::MolgenDB.to_string();
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::FORMLISTBYPROCESSID,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!(
                "{}|{}",
                database,
                format!(
                    "{};*:{}", // Patient Id; Process Id
                    TEST_PVAL_ID,
                    QueryType::QueryFormListByProcessIdResultData.to_string()
                )
            )
        ).build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(
            USER_IDENT,
            &database,
            None,
            &protocol,
            BuildOperationHandler
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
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
                                &[function_name!(), &output]
                            );

                            let s = serde_json::to_string_pretty(&processes[0]);
                            if let Ok(data) = s {
                                let _ = writefilefromstring(
                                    &format!("{}/formlistbyprocessId.json", "/tmp"),
                                    &data
                                );
                            }
                        }
                    } else {
                        Common::Logging::Logger::Log::Dump(
                            "Testfunction '{}':\n{}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[function_name!(), &processResult.err().as_ref().unwrap().to_string()]
                        );
                    }

                    result = true;
                }
            }
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test7_seqmanager_formfieldsbyformid() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let database = KindOfDatabase::MolgenDB.to_string();
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::FORMFIELDSBYFORMID,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!(
                "{}|{}",
                database,
                format!(
                    "{};*;{}:{}:{}", // Patient Id;Process Id;Form Id
                    TEST_PVAL_ID,
                    TEST_FORM_ID,
                    QueryType::QueryFormListByProcessIdResultData.to_string(),
                    QueryType::QueryFieldListResultData.to_string()
                )
            )
        ).build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(
            USER_IDENT,
            &database,
            None,
            &protocol,
            BuildOperationHandler
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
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
                            &[function_name!(), &output]
                        );

                        let s = serde_json::to_string_pretty(&forms[0]);
                        if let Ok(data) = s {
                            let _ = writefilefromstring(
                                &format!("{}/formfieldsbyformId.json", "/tmp"),
                                &data
                            );
                        }
                    } else {
                        Common::Logging::Logger::Log::Dump(
                            "Testfunction '{}':\n{}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[function_name!(), &formsResult.err().as_ref().unwrap().to_string()]
                        );
                    }
                    result = true;
                }
            }
        }

        assert!(result);
    }

    #[named]
    #[test]
    fn run_test8_seqmanager_saveformbypatient() {
        Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

        let json = readfiletostring(
            &format!("{}/62443faf-f386-4de5-a149-061a28c54c47_response_1744292576089.json", "/tmp")
        ).unwrap();

        let database = KindOfDatabase::MolgenDB.to_string();
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::FORMBYPATIENTID,
            KindOfRepoType::PERSISTREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Save,
            &format!(
                "{}|{}",
                database,
                format!(
                    "{};{};{};{}:{}:{}:{}:{}:{}:{}", //Process Value Id;Patient Id;Process Id
                    TEST_PVAL_ID,
                    TEST_PAT_ID,
                    TEST_PROC_ID,
                    general_purpose::STANDARD.encode(&json),
                    WriteToDBType::InsertProcessValues.to_string(),
                    WriteToDBType::UpdateProcessValues.to_string(),
                    WriteToDBType::InsertFormValues.to_string(),
                    WriteToDBType::UpdateFormValues.to_string(),
                    WriteToDBType::InsertFormFormValues.to_string(),
                    WriteToDBType::UpdateFormFormValues.to_string()
                )
            )
        ).build();

        let mut result = false;
        let response = UseCases::ApplyPatientManager(
            USER_IDENT,
            &database,
            None,
            &protocol,
            BuildOperationHandler
        );
        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let resultData = serde_json::from_str::<Entities::Data::Result::ResultData>(
                        &json
                    );
                    if let Ok(result) = resultData.as_ref() {
                        let output = format!("** JSON result:\n{}\n", result.to_json().unwrap());
                        Common::Logging::Logger::Log::Dump(
                            "Testfunction '{}':\n{}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[function_name!(), &output]
                        );

                        let s = serde_json::to_string_pretty(&result);
                        if let Ok(data) = s {
                            let _ = writefilefromstring(
                                &format!("{}/saveformbypatient.json", "/tmp"),
                                &data
                            );
                        }
                    } else {
                        Common::Logging::Logger::Log::Dump(
                            "Testfunction '{}':\n{}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[function_name!(), &resultData.err().as_ref().unwrap().to_string()]
                        );
                    }

                    result = true;
                }
            }
        }

        assert!(result);
    }
}
