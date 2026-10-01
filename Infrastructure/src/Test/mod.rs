//! Integration tests for the `Infrastructure` crate.
//!
//! The tests in this module intentionally differ from the pure unit tests in
//! `Infrastructure/src/lib.rs`:
//!
//! - they exercise the real plugin and database wiring,
//! - they use the runtime plugin layout under `deployment/{debug|release}/plugins`,
//! - and the database credentials are always resolved from `database.ini`.
//!
//! Most tests are marked as ignored because they require a reachable MSSQL
//! database. Run them explicitly with:
//!
//! ```bash
//! cargo test -p Infrastructure -- --ignored --test-threads=1
//! ```
//!
//! Optional environment variables:
//!
//! - `EZF_TEST_DATABASE_INI`: absolute or relative path to the `database.ini`
//!   file that should be used for integration tests. If not set,
//!   `Plugins/Database/MolgenDB/database.ini` is used.
//! - `EZF_TEST_USER`: test user identifier. Defaults to `integration_test`.
//! - `EZF_RUN_MUTATING_INTEGRATION_TESTS=true`: enables tests that would write
//!   data. Mutating tests are disabled by default.

#[cfg(test)]
mod infrastructure_integration_tests {
    use crate::Datasource::PLUGIN_CONFIGFILE;
    use base64::Engine;
    use FilterContracts::FilterRoot;
    use Common::{ Database::MsSql::Config::MsSqlConfig::Config, Helper::Functions::getHomeDir };
    use Entities::Data::ProcessCore::Process;
    use PluginContracts::ApiContract::{ PluginEndpointRequest, PluginHttpMethod, PluginPrincipal };
    use std::{ collections::HashMap, env, fs, path::{ Path, PathBuf }, sync::Once };

    type TestResult<T = ()> = anyhow::Result<T>;

    const DEFAULT_TEST_USER: &str = "test_generator";
    const MOLGEN_DB: &str = "MolgenDB";
    const DB_INI_REQUIRED_KEYS: [&str; 4] = ["USERNAME", "PASSWORD", "DBSERVER", "DATABASENAME"];
    const TEST_PATIENT_FILTER: &str =
        "table=patients&filter=eyJ0YWJsZWZpbHRlcnF1ZXJ5Ijp7InR5cGUiOiJvYmplY3QiLCJwcm9wZXJ0aWVzIjp7InNvcnRpbmciOm51bGwsImZpbHRlcmluZyI6eyJ0eXBlIjoib2JqZWN0IiwiZGVzY3JpcHRpb24iOiIiLCJjb25qdW5jdGlvbnMiOltdLCJjb2x1bW5zIjpbXX0sInN0YXJ0cm93IjpudWxsLCJlbmRyb3ciOm51bGx9LCJyZXF1aXJlZCI6W119fQ==";
    static TEST_ENV: Once = Once::new();

    fn test_patient_filter() -> FilterRoot {
        let encoded = TEST_PATIENT_FILTER
            .split("filter=")
            .nth(1)
            .expect("test filter must contain a filter parameter");
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("test patient filter must be valid base64");
        serde_json::from_slice(&decoded).expect("test patient filter must be valid JSON")
    }

    // #[derive(Debug, Default, Clone, PartialEq)]
    // struct ScalarI32 {
    //     value: i32,
    // }

    // impl SequentiallyData<MssqlRowWrapper> for ScalarI32 {
    //     type Error = welds_connections::Error;

    //     fn try_from(row: &MssqlRowWrapper) -> Result<Self, Self::Error> {
    //         Ok(Self {
    //             value: row.try_get("value")?,
    //         })
    //     }
    // }

    fn repository_root() -> PathBuf {
        Path::new(getHomeDir()).to_path_buf()
    }

    fn source_molgendb_dir() -> PathBuf {
        repository_root().join("Plugins").join("Database").join(MOLGEN_DB)
    }

    fn runtime_plugin_root() -> PathBuf {
        repository_root()
            .join("deployment")
            .join(if cfg!(debug_assertions) { "debug" } else { "release" })
            .join("plugins")
    }

    fn runtime_molgendb_dir() -> PathBuf {
        runtime_plugin_root().join("Database").join(MOLGEN_DB)
    }

    fn database_ini_path() -> PathBuf {
        env::var_os("EZF_TEST_DATABASE_INI")
            .map(PathBuf::from)
            .map(|path| {
                if path.is_absolute() { path } else { repository_root().join(path) }
            })
            .unwrap_or_else(|| source_molgendb_dir().join("database.ini"))
    }

    fn test_user() -> String {
        env::var("EZF_TEST_USER").unwrap_or_else(|_| DEFAULT_TEST_USER.to_string())
    }

    fn setup_runtime_environment() -> TestResult {
        TEST_ENV.call_once(|| {
            unsafe {
                env::set_var("EZFBACKEND_HOME", repository_root());
            }
        });

        let source_ini = database_ini_path();
        anyhow::ensure!(
            source_ini.exists(),
            "database.ini not found at {}. Set EZF_TEST_DATABASE_INI if a different file should be used.",
            source_ini.display()
        );

        let runtime_dir = runtime_molgendb_dir();
        fs::create_dir_all(&runtime_dir)?;

        let runtime_ini = runtime_dir.join("database.ini");
        let source_canonical = source_ini.canonicalize().ok();
        let runtime_canonical = runtime_ini.canonicalize().ok();

        if source_canonical != runtime_canonical {
            fs::copy(&source_ini, &runtime_ini)?;
        }

        Ok(())
    }

    fn read_database_ini() -> TestResult<HashMap<String, String>> {
        let path = database_ini_path();
        let content = fs
            ::read_to_string(&path)
            .map_err(|error| anyhow::anyhow!("failed to read {}: {error}", path.display()))?;

        let values = content
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with(';'))
            .filter_map(|line| line.split_once('|'))
            .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
            .collect::<HashMap<_, _>>();

        Ok(values)
    }

    fn assert_database_ini_complete(values: &HashMap<String, String>) -> TestResult {
        for key in DB_INI_REQUIRED_KEYS {
            let value = values.get(key).map(String::as_str).unwrap_or_default();
            anyhow::ensure!(!value.trim().is_empty(), "database.ini key {key} is missing or empty");
        }
        Ok(())
    }

    fn load_mssql_config_from_database_ini() -> TestResult<Config> {
        let source_dir = source_molgendb_dir();
        let config_path = source_dir.join(PLUGIN_CONFIGFILE);
        let database_ini = database_ini_path();

        let mut config_json = serde_json::from_str::<serde_json::Value>(
            &fs
                ::read_to_string(&config_path)
                .map_err(|error|
                    anyhow::anyhow!("failed to read {}: {error}", config_path.display())
                )?
        )?;

        config_json["placeholderinifile"] = serde_json::Value::String(
            database_ini.to_string_lossy().into_owned()
        );

        let config = Config::builder()
            .read_config(&serde_json::to_string(&config_json)?)
            .map_err(|error| anyhow::anyhow!("invalid MolgenDB config: {error}"))?
            .build(None);

        Ok(config)
    }

    fn assert_repository_json_not_empty(json: &str) -> TestResult {
        anyhow::ensure!(!json.trim().is_empty(), "repository JSON must not be empty");
        let value = serde_json::from_str::<serde_json::Value>(json)?;
        anyhow::ensure!(!value.is_null(), "repository JSON must contain a non-null value");
        Ok(())
    }

    fn run_process_tracker_endpoint(
        endpoint_id: &str,
        raw_path: &str,
        query: &str
    ) -> TestResult<String> {
        setup_runtime_environment()?;

        let user = test_user();
        let request = PluginEndpointRequest {
            endpoint_id: endpoint_id.to_owned(),
            method: PluginHttpMethod::Get,
            raw_path: raw_path.to_owned(),
            base_path: "/".to_owned(),
            raw_query: Some(format!("query={query}")),
            content_type: None,
            body: Vec::new(),
            principal: PluginPrincipal {
                user_id: user.clone(),
                username: user,
                given_name: String::new(),
                family_name: String::new(),
                groups: Vec::new(),
                session_id: String::new(),
            },
        };

        let response = PluginHost::Factory::handle_endpoint("ProcessTracker", request)?;
        anyhow::ensure!(
            (200..300).contains(&response.status),
            "ProcessTracker endpoint returned HTTP {}: {}",
            response.status,
            String::from_utf8_lossy(&response.body)
        );

        let json = String::from_utf8(response.body)?;
        assert_repository_json_not_empty(&json)?;
        Ok(json)
    }

    #[test]
    fn database_ini_contains_required_connection_keys() -> TestResult {
        let values = read_database_ini()?;
        assert_database_ini_complete(&values)
    }

    #[test]
    fn mssql_config_is_resolved_from_database_ini() -> TestResult {
        let ini_values = read_database_ini()?;
        assert_database_ini_complete(&ini_values)?;

        let config = load_mssql_config_from_database_ini()?;

        let resolved_user = Common::Helper::Functions
            ::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                "USERNAME",
                &config.user
            )
            .map_err(|_|
                anyhow::anyhow!("USERNAME placeholder could not be resolved from database.ini")
            )?;

        let resolved_server = Common::Helper::Functions
            ::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                "DBSERVER",
                &config.dbserver
            )
            .map_err(|_|
                anyhow::anyhow!("DBSERVER placeholder could not be resolved from database.ini")
            )?;

        let resolved_database = Common::Helper::Functions
            ::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                "DATABASENAME",
                &config.database_name
            )
            .map_err(|_|
                anyhow::anyhow!("DATABASENAME placeholder could not be resolved from database.ini")
            )?;

        assert_eq!(resolved_user, ini_values["USERNAME"]);
        assert_eq!(resolved_server, ini_values["DBSERVER"]);
        assert_eq!(resolved_database, ini_values["DATABASENAME"]);
        Ok(())
    }

    #[test]
    #[ignore = "requires deployed database plugins and a reachable database"]
    fn database_connection_can_be_verified_through_database_capability() -> TestResult {
        setup_runtime_environment()?;

        crate::Datasource::DatabaseExecutor
            ::test_connection()
            .map_err(|error| anyhow::anyhow!(error))
    }

    // #[test]
    // #[ignore = "requires a reachable MSSQL database configured by database.ini"]
    // fn mssql_connection_can_be_established_from_database_ini() -> TestResult {
    //     let config = load_mssql_config_from_database_ini()?;
    //     let mut connector = Common::Database::MsSql::establish_connector(&config)?;

    //     let rows = Common::Database::MsSql::fetch_data_sequentially::<ScalarI32>(
    //         "SELECT CAST(1 AS INT) AS value",
    //         &[],
    //         &mut connector
    //     )?;

    //     Common::Database::MsSql::remove_connector().ok();

    //     anyhow::ensure!(rows.len() == 1, "expected exactly one health-check row");
    //     assert_eq!(rows[0].value, 1);
    //     Ok(())
    // }

    #[test]
    #[ignore = "requires deployed plugins and a reachable MSSQL database configured by database.ini"]
    fn molgendb_plugin_can_be_loaded_with_database_ini_configuration() -> TestResult {
        setup_runtime_environment()?;

        let loaded = PluginHost::Factory::load_plugin_if_missing(
            MOLGEN_DB,
            &runtime_molgendb_dir().to_string_lossy()
        )?;

        anyhow::ensure!(loaded, "MolgenDB plugin was not loaded");

        let is_loaded = PluginHost::Factory::with_plugin_by_name(MOLGEN_DB, |plugin| {
            plugin.isLoaded()
        }).unwrap_or(false);

        anyhow::ensure!(is_loaded, "MolgenDB plugin is not marked as loaded");
        Ok(())
    }

    #[test]
    #[ignore = "requires deployed plugins and a reachable MSSQL database configured by database.ini"]
    fn patient_list_can_be_loaded_through_patient_manager() -> TestResult {
        setup_runtime_environment()?;

        let patient_manager = crate::PatientManager::build_service();
        let patients = patient_manager.get_patient_list(&test_user(), test_patient_filter())?;

        anyhow::ensure!(!patients.is_empty(), "PatientManager returned an empty patient list");

        for patient in &patients {
            anyhow::ensure!(
                patient.id.as_deref().is_some_and(|id| !id.is_empty()),
                "patient list entry is missing an id"
            );
            anyhow::ensure!(
                !patient.first_name.is_empty(),
                "patient list entry is missing first_name"
            );
            anyhow::ensure!(
                !patient.last_name.is_empty(),
                "patient list entry is missing last_name"
            );
            anyhow::ensure!(
                !patient.primary_hospital_id.is_empty(),
                "patient list entry is missing primary_hospital_id"
            );

            if let Some(identifiers) = patient.identifiers.as_ref() {
                anyhow::ensure!(
                    identifiers.iter().all(|identifier| !identifier.identifierType.is_empty()),
                    "patient identifier has an empty type"
                );
            }
        }

        Ok(())
    }

    #[test]
    #[ignore = "requires deployed plugins and a reachable MSSQL database configured by database.ini"]
    fn patient_list_can_be_loaded_through_patient_manager_without_filter() -> TestResult {
        setup_runtime_environment()?;

        let patient_manager = crate::PatientManager::build_service();
        let patients = patient_manager.get_patient_list(&test_user(), FilterRoot::default())?;

        anyhow::ensure!(!patients.is_empty(), "PatientManager returned an empty patient list");
        Ok(())
    }

    #[test]
    #[ignore = "requires deployed plugins and a reachable MSSQL database configured by database.ini"]
    fn process_templates_can_be_loaded_from_process_tracker_endpoint() -> TestResult {
        let json = run_process_tracker_endpoint(
            "get-process-list-by-id",
            "/getProcessListById",
            "template=true&includeInactives=false"
        )?;

        let templates = serde_json::from_str::<Option<Vec<Process>>>(&json)?;
        let templates = templates.ok_or_else(||
            anyhow::anyhow!("ProcessTracker returned no process template list")
        )?;
        anyhow::ensure!(
            !templates.is_empty(),
            "ProcessTracker returned an empty process template list"
        );

        Ok(())
    }

    #[test]
    #[ignore = "requires deployed plugins and a reachable MSSQL database configured by database.ini"]
    fn patient_row_count_can_be_loaded_through_patient_manager() -> TestResult {
        setup_runtime_environment()?;

        let patient_manager = crate::PatientManager::build_service();
        let count = patient_manager.get_patient_row_count(&test_user(), test_patient_filter())?;

        eprintln!("PatientManager returned patient row count: {count}");
        Ok(())
    }

    #[test]
    #[ignore = "requires deployed plugins and a reachable MSSQL database configured by database.ini"]
    fn patient_row_count_can_be_loaded_through_patient_manager_without_filter() -> TestResult {
        setup_runtime_environment()?;

        let patient_manager = crate::PatientManager::build_service();
        let count = patient_manager.get_patient_row_count(&test_user(), FilterRoot::default())?;

        eprintln!("PatientManager returned unfiltered patient row count: {count}");
        Ok(())
    }

    #[test]
    fn mutating_database_integration_tests_are_explicitly_opt_in() -> TestResult {
        let enabled = env
            ::var("EZF_RUN_MUTATING_INTEGRATION_TESTS")
            .map(|value| value.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        if !enabled {
            eprintln!(
                "Skipping mutating Infrastructure integration test. Set EZF_RUN_MUTATING_INTEGRATION_TESTS=true to enable."
            );
            return Ok(());
        }

        anyhow::bail!(
            "No mutating Infrastructure integration test has been enabled yet. Add deterministic fixture data before enabling writes."
        )
    }
}
