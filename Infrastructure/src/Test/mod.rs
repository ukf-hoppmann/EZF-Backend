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
    use base64::Engine;
    use FilterContracts::FilterRoot;
    use Entities::Data::ProcessCore::Process;
    use ApplicationConfig::home_dir;
    use std::{ env, fs, path::{ Path, PathBuf }, sync::Once };
    use PluginContracts::ApiContract::{ PluginEndpointRequest, PluginHttpMethod, PluginPrincipal };

    type TestResult<T = ()> = anyhow::Result<T>;

    const DEFAULT_TEST_USER: &str = "test_generator";
    const MOLGEN_DB: &str = "MolgenDB";
    const TEST_PATIENT_FILTER: &str =
        "table=patients&filter=eyJ0YWJsZWZpbHRlcnF1ZXJ5Ijp7InR5cGUiOiJvYmplY3QiLCJwcm9wZXJ0aWVzIjp7InNvcnRpbmciOm51bGwsImZpbHRlcmluZyI6eyJ0eXBlIjoib2JqZWN0IiwiZGVzY3JpcHRpb24iOiIiLCJjb25qdW5jdGlvbnMiOltdLCJjb2x1bW5zIjpbXX0sInN0YXJ0cm93IjpudWxsLCJlbmRyb3ciOm51bGx9LCJyZXF1aXJlZCI6W119fQ==";
    static TEST_ENV: Once = Once::new();

    fn test_patient_filter() -> FilterRoot {
        let encoded = TEST_PATIENT_FILTER.split("filter=")
            .nth(1)
            .expect("test filter must contain a filter parameter");
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("test patient filter must be valid base64");
        serde_json::from_slice(&decoded).expect("test patient filter must be valid JSON")
    }

    fn repository_root() -> PathBuf {
        Path::new(&home_dir()).to_path_buf()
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

        let response = PluginHost::Factory::handle_endpoint(request)?;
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
    #[ignore = "requires deployed database plugins and a reachable database"]
    fn database_connection_can_be_verified_through_database_capability() -> TestResult {
        setup_runtime_environment()?;

        crate::Datasource::DatabaseExecutor
            ::test_connection()
            .map_err(|error| anyhow::anyhow!(error))
    }

    #[test]
    #[ignore = "requires deployed plugins and a reachable MSSQL database configured by database.ini"]
    fn molgendb_plugin_can_be_loaded_with_database_ini_configuration() -> TestResult {
        setup_runtime_environment()?;

        let load_path = runtime_molgendb_dir();
        let report = PluginHost::Factory::load_plugins_with_policy(
            &load_path.to_string_lossy(),
            PluginHost::Factory::PluginLoadPolicy::optional_all()
        )?;

        anyhow::ensure!(
            report.loaded_count() > 0 ||
                PluginHost::Factory::is_plugin_loaded(MOLGEN_DB, &load_path.to_string_lossy())?,
            "MolgenDB plugin was not loaded"
        );

        let is_loaded = PluginHost::Factory::plugin_health_by_name(MOLGEN_DB)
            .map(|health| health.state == PluginHost::Factory::PluginHealthState::Ready)
            .unwrap_or(false);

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
