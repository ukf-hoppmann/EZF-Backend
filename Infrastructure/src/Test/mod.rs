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
    use ApplicationConfig::home_dir;
    use std::{ env, fs, path::{ Path, PathBuf }, sync::Once };
    use PluginContracts::ApiContract::{ PluginEndpointRequest, PluginHttpMethod, PluginPrincipal };
    use PluginHost::PluginHostInstance::{
        PluginExecutorSelection,
        PluginHostConfig,
        PluginHostInstance,
        PluginLoadPolicy,
        PluginRuntimeConfig,
        PluginHealthState,
        ProcessExecutorConfig,
    };

    type TestResult<T = ()> = anyhow::Result<T>;

    const DEFAULT_TEST_USER: &str = "test_generator";
    const MOLGEN_DB: &str = "MolgenDB";
    static TEST_ENV: Once = Once::new();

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
        runtime_plugin_root().join("database").join(MOLGEN_DB)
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

    fn test_plugin_host() -> TestResult<PluginHostInstance> {
        let mut config = PluginHostConfig::default();
        config.plugin_root = runtime_plugin_root();
        config.runtime = PluginRuntimeConfig::default();
        config.executor = PluginExecutorSelection::InProcess;
        config.process_executor = ProcessExecutorConfig::default();

        let host = PluginHostInstance::new(config);
        host
            .register_database_executor(
                crate::Datasource::DatabaseExecutor::execute_database_callback,
                crate::Datasource::DatabaseExecutor::free_database_callback_buffer
            )
            .map_err(anyhow::Error::msg)?;
        Ok(host)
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
        let host = test_plugin_host()?;
        host.load_database_plugins().map_err(anyhow::Error::msg)?;
        anyhow::ensure!(
            host.has_database_plugin(),
            "database data-source plugin must be loaded before integration endpoint execution"
        );

        let user = test_user();
        let request = PluginEndpointRequest {
            request_id: None,
            endpoint_id: endpoint_id.to_owned(),
            method: PluginHttpMethod::Get,
            raw_path: raw_path.to_owned(),
            base_path: "/".to_owned(),
            // Exercise the canonical direct-query contract exposed by the plugin manifest.
            raw_query: Some(query.to_owned()),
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

        let response = host.handle_endpoint(request)?;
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
        let host = test_plugin_host()?;
        host.load_database_plugins().map_err(anyhow::Error::msg)?;
        anyhow::ensure!(
            host.has_database_plugin(),
            "database data-source plugin must be loaded before the connectivity probe"
        );

        crate::Datasource::DatabaseExecutor
            ::test_connection_with_host(&host)
            .map_err(|error| anyhow::anyhow!(error))
    }

    #[test]
    #[ignore = "requires deployed plugins and a reachable MSSQL database configured by database.ini"]
    fn molgendb_plugin_can_be_loaded_with_database_ini_configuration() -> TestResult {
        setup_runtime_environment()?;

        let load_path = runtime_molgendb_dir();
        let host = test_plugin_host()?;
        let report = host.load_plugins_with_policy(
            &load_path.to_string_lossy(),
            PluginLoadPolicy::optional_all()
        )?;

        anyhow::ensure!(
            report.loaded_count() > 0 ||
                host.is_plugin_loaded(MOLGEN_DB, &load_path.to_string_lossy())?,
            "MolgenDB plugin was not loaded"
        );

        let is_loaded = host
            .plugin_health_by_name(MOLGEN_DB)
            .map(|health| health.state == PluginHealthState::Ready)
            .unwrap_or(false);

        anyhow::ensure!(is_loaded, "MolgenDB plugin is not marked as loaded");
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

        let templates = serde_json::from_str::<Option<Vec<serde_json::Value>>>(&json)?;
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
