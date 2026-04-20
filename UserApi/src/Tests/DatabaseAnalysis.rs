/// Processes the persistence of all patients for database analysis.
///
/// This function retrieves the main configuration, determines the appropriate plugin for processing,
/// and applies the plugin to persist all patient data for debugging purposes. It constructs the necessary
/// parameters for the plugin, executes it, and attempts to parse the response into `PersistData`.
/// If parsing fails, it tries to parse the response into `ErrorData` and returns an appropriate error.
///
/// # Returns
/// - `Ok(PersistData)` if the persistence operation succeeds and the data is parsed successfully.
/// - `Err(ErrorData)` if there is a failure in persisting or parsing the data.
///
/// # Errors
/// Returns an `ErrorData` if any step in the process fails, including configuration retrieval,
/// plugin application, or data parsing.
///
/// # Example
/// ```rust
/// let result = processPersistAllPatientsForDatabaseAnylysis();
/// match result {
///     Ok(data) => println!("Persistence successful: {:?}", data),
///     Err(error) => eprintln!("Persistence failed: {:?}", error),
/// }
/// ```
use Entities::Data::{ ConfigMapper::findValue, Error::ErrorData, PersistCore::PersistData };
use Infrastructure::{ Datasource::WriteToDBType, MainSetup::MainConfigFactory };

#[allow(dead_code)]
fn processPersistAllPatientsForDatabaseAnylysis() -> anyhow::Result<PersistData, ErrorData> {
    let mainConfig = MainConfigFactory::getConfig();
    let function =
        UseCases::Protocol::ProcessTrackerFuncton::PersistAllPatientsForAnalysis.to_string();

    let pluginnameOption = findValue(&function, &mainConfig.function_modules);
    if let Some(pluginname) = pluginnameOption {
        let params = format!(
            "{};{}:{}:{}:{}:{}:{}",
            mainConfig.systemuser,
            WriteToDBType::InsertProcessValues.to_string(),
            WriteToDBType::UpdateProcessValues.to_string(),
            WriteToDBType::InsertFormValues.to_string(),
            WriteToDBType::UpdateFormValues.to_string(),
            WriteToDBType::InsertFormFormValues.to_string(),
            WriteToDBType::UpdateFormFormValues.to_string()
        );
        let response = UseCases::Plugin::Factory::apply_plugin(
            &mainConfig.systemuser,
            pluginname,
            None,
            &function,
            &params
        );

        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let persistResult = serde_json::from_str::<PersistData>(&json);
                    if let Ok(persistData) = persistResult {
                        return Ok(persistData);
                    } else {
                        if persistResult.is_err() {
                            let errorResult = serde_json::from_str::<ErrorData>(&json);
                            if let Ok(errorData) = errorResult {
                                return Err(errorData);
                            } else {
                                return Err(Entities::Data::Error::ErrorData {
                                    userMessage: "Failed to parse persisted data.".to_string(),
                                    detailedMessage: Some(persistResult.err().unwrap().to_string()),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    Err(Entities::Data::Error::ErrorData {
        userMessage: "Failed to persist all patients".to_string(),
        detailedMessage: Some(
            "An unknown error occurred while persisting the savin process".to_string()
        ),
    })
}

#[cfg(test)]
mod analysis_database_tests {
    use crate::Tests::DatabaseAnalysis::processPersistAllPatientsForDatabaseAnylysis;
    use Infrastructure::MainSetup::prepareStartup;

    #[test]
    fn test_PersistAllPatients() {
        let result = prepareStartup();
        let _ = processPersistAllPatientsForDatabaseAnylysis();
        assert!(result.is_ok());
    }
}
