//! Utility functions for system-user provisioning, import/export workflows, and database connectivity checks.
//!
//! Responsibilities include:
//! - Creating a deterministic system user from configuration.
//! - Exporting data using loaded plugins.
//! - Importing one or many JSON files (or templates) with structured error handling.
//! - Verifying database connectivity through the loaded database capability.
//! - Emitting consistent log messages for operational visibility.

/// Creates (or ensures) the configured system user exists in the target system.
///
/// The user name is derived from `main_config.systemuser` using `<first>_<last>` semantics,
/// with a fallback to the local default system user and finally `("test", "generator")` if parsing fails.
///
/// Returns the resolved username on success, or a human-readable error string on failure.

/// Exports data for `username` to the path provided by CLI arguments.
///
/// Validates that an export path is present, attempts to load plugins, then delegates to
/// the exporter API call. On exporter failure, returns a normalized `CliError` including
/// a UTC timestamp and optional details.

/// Imports data for `username` based on CLI arguments.
///
/// Supports:
/// - Directory mode (`--dir`): imports all `*.json` files sorted lexicographically.
/// - List mode: imports comma-separated file paths.
///
/// Logs per-file success/failure and stops at the first import error.

/// Tests connectivity through the configured database data-source capability.
///
/// The concrete database plugin is resolved by the plugin host; this function does not know
/// the plugin name or read its configuration directly.
///
/// Returns `true` if the connection test succeeds; otherwise logs the failure and returns `false`.

/// Builds the list of files to import from CLI arguments.
///
/// In directory mode, expands `*.json` files via globbing.
/// Otherwise, parses comma-separated paths from the provided import argument.
///
/// Returns a normalized list of file paths or a structured `CliError`.

/// Collects all JSON files in the given directory path using a glob pattern.
///
/// Returns sorted file paths on success.
/// Returns `CliError` when the glob pattern is invalid or directory entries cannot be read.

/// Imports a single JSON file for `username`.
///
/// Steps:
/// 1. Read file content.
/// 2. Parse JSON payload.
/// 3. Load plugins.
/// 4. Delegate to importer API.
///
/// Returns `Ok(())` on success, or `CliError` with contextual message/details on failure.

/// Logs the result of an import attempt in a consistent format.
///
/// - In template mode, logs without numeric prefix.
/// - In regular file mode, includes an aligned index prefix.
/// - Uses `Info` level for success and `Error` level for failures.

/// Creates a standardized `CliError` from a user-facing message and optional details.

/// Returns the current UTC timestamp formatted as `YYYY-MM-DDTHH:MM:SS UTC`.
use crate::args::Args;
use crate::plugin_runtime;
use UseCases::{
    DataTransfer::Application::service::DatasetTransferService,
    UserIdentity::Domain::UserCore::UserCore,
};
use ApplicationConfig::MainConfig;
use PluginHost::PluginHostInstance::PluginHostInstance;
use std::sync::Arc;
use glob::glob;
use std::path::Path;

#[derive(Debug, Clone)]
pub(crate) struct CliError {
    pub message: String,
    pub details: Option<String>,
}

impl CliError {
    fn new(message: impl Into<String>, details: Option<impl Into<String>>) -> Self {
        Self {
            message: message.into(),
            details: details.map(Into::into),
        }
    }
}

pub(crate) fn create_system_user(
    main_config: &MainConfig,
    plugin_host: Arc<PluginHostInstance>
) -> Result<String, String> {
    const DEFAULT_SYSTEM_USER: &str = "test_generator";
    let fallback_user = DEFAULT_SYSTEM_USER.split_once('_').unwrap_or(("test", "generator"));
    let (given_name, family_name) = main_config.systemuser.split_once('_').unwrap_or(fallback_user);

    let username = format!("{}_{}", given_name, family_name);
    let user = UserCore {
        id: uuid::Uuid::new_v4().to_string(),
        user_id: String::default(),
        user_name: username.clone(),
        first_name: given_name.to_string(),
        last_name: family_name.to_string(),
        api_key: None,
    };

    plugin_runtime::ensure_database_plugin_for_cli(&plugin_host, "system-user provisioning")?;

    let user_service = Infrastructure::UserIdentity::build_service_with_host(
        Arc::clone(&plugin_host)
    );
    user_service
        .persist_user(&username, true, &main_config.systemuser, user)
        .map_err(|error| error.to_string())?;
    Ok(username)
}

#[cfg(all(feature = "component-test-auth", debug_assertions))]
/// Ensures the database identity backing the synthetic Selenium principal exists.
///
/// This is called only for an explicitly enabled component-test auto-login server. It first
/// ensures the configured system user exists (so the Selenium row has a valid creator), then
/// persists the exact identity used by the synthetic API session. UserIdentity's existing
/// insert-or-update behavior makes repeated backend starts idempotent.
pub(crate) fn ensure_component_test_auth_user(
    main_config: &MainConfig,
    plugin_host: Arc<PluginHostInstance>
) -> Result<(), String> {
    let system_username = create_system_user(main_config, Arc::clone(&plugin_host))?;
    let user_service = Infrastructure::UserIdentity::build_service_with_host(plugin_host);
    let user = UserApi::ApiHelper::component_test_identity::user_core();

    user_service
        .persist_user(
            UserApi::ApiHelper::component_test_identity::AUTHENTICATED_USER,
            false,
            &main_config.systemuser,
            user
        )
        .map_err(|error| format!("failed to persist Selenium component-test user: {error}"))?;

    log::info!(
        target: crate::LOGGER_TARGET,
        "COMPONENT_TEST_AUTH_USER_READY username={} authenticated_user={} system_user={}",
        UserApi::ApiHelper::component_test_identity::USERNAME,
        UserApi::ApiHelper::component_test_identity::AUTHENTICATED_USER,
        system_username
    );
    Ok(())
}

pub(crate) fn export_files(
    args: &Args,
    username: &str,
    plugin_host: Arc<PluginHostInstance>
) -> Option<CliError> {
    let Some(path) = args.export_path.as_ref() else {
        return Some(
            make_error(
                "Export path is missing.",
                Some("Use --export <directory> to specify the target directory.")
            )
        );
    };

    // Register the DataSource provider before Domain plugins; shutdown also uses manifest kinds
    // so this remains safe when an earlier CLI action has already loaded part of the catalog.
    if
        let Err(error) = plugin_runtime::ensure_database_plugin_for_cli(
            &plugin_host,
            "dataset export"
        )
    {
        return Some(make_error("Failed to load database plugin for export.", Some(&error)));
    }

    let _ = plugin_runtime
        ::load_domain_plugins(&plugin_host)
        .map(|_| ())
        .map_err(|error| {
            log::error!(target: crate::LOGGER_TARGET, "Failed to load Domain plugins for dataset export: {}", error);
        })
        .unwrap_or(());

    let dataset_transfer = Infrastructure::DataTransfer::build_service_with_host(
        Arc::clone(&plugin_host)
    );
    dataset_transfer
        .export_dataset(username, path, args.template)
        .err()
        .map(|error| {
            let details = error.to_string();
            make_error(
                &format!("Failed to export file(s) from database on {}.", timestamp_utc()),
                Some(details.as_str())
            )
        })
}

pub(crate) fn import_files(
    args: &Args,
    username: &str,
    plugin_host: Arc<PluginHostInstance>
) -> Result<(), CliError> {
    let files = import_file_list(args)?;

    if files.is_empty() {
        log::warn!(target: crate::LOGGER_TARGET, "No import files found.");
        return Ok(());
    }

    plugin_runtime
        ::ensure_database_plugin_for_cli(&plugin_host, "dataset import")
        .map_err(|error| {
            make_error("Failed to load database plugin for import.", Some(&error))
        })?;

    let dataset_transfer = Infrastructure::DataTransfer::build_service_with_host(
        Arc::clone(&plugin_host)
    );

    for (index, filename) in files.iter().enumerate() {
        let result = import_one_file(
            &dataset_transfer,
            filename,
            username,
            args.template,
            &plugin_host
        );
        log_import_result(index, filename, args.template, result.as_ref().err());
        result?;
    }

    Ok(())
}

pub(crate) fn test_database_connection(plugin_host: &PluginHostInstance) -> bool {
    if
        let Err(error) = plugin_runtime::ensure_database_plugin_for_cli(
            plugin_host,
            "database connectivity test"
        )
    {
        log::error!(target: crate::LOGGER_TARGET, "Database plugin loading failed: {}", error);
        return false;
    }

    match Infrastructure::Datasource::DatabaseExecutor::test_connection_with_host(plugin_host) {
        Ok(()) => {
            log::info!(target: crate::LOGGER_TARGET, "Database capability connectivity test succeeded");
            true
        }
        Err(error) => {
            log::error!(target: crate::LOGGER_TARGET, "Database capability connectivity test failed: {}", error);
            false
        }
    }
}

pub(crate) fn get_plugins_catalog(plugin_host: &PluginHostInstance) -> Result<usize, CliError> {
    let has_catalog = plugin_runtime
        ::load_domain_plugins(plugin_host)
        .map(|report| report.loaded_count());

    has_catalog.map_err(|error| {
        make_error("Failed to load plugins for catalog.", Some(&error.to_string()))
    })?;

    let mut count = 0;
    let catalog = plugin_host.plugin_catalog();
    for (name, manifest) in &catalog.plugins {
        count += if !manifest.endpoints.is_empty() { 1 } else { 0 };
        for endpoint in &manifest.endpoints {
            println!(
                "{}\tv{}/{}:\tmethod: {:?},\tendpoint: {}",
                name,
                manifest.version,
                manifest.contract_version,
                endpoint.method,
                endpoint.path
            );
        }
    }

    Ok(count)
}

fn import_file_list(args: &Args) -> Result<Vec<String>, CliError> {
    let Some(path) = args.import_path.as_ref() else {
        return Err(
            make_error(
                "Import path is missing.",
                Some("Use --import <directory-or-files> to specify import input.")
            )
        );
    };

    if args.dir {
        return collect_json_files(path);
    }

    Ok(
        path
            .to_string_lossy()
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .collect()
    )
}

fn collect_json_files(path: &Path) -> Result<Vec<String>, CliError> {
    let pattern = path.join("*.json").to_string_lossy().into_owned();
    let entries = glob(&pattern).map_err(|error| {
        make_error(&format!("Invalid import glob pattern '{}'.", pattern), Some(&error.to_string()))
    })?;

    let mut files = Vec::new();
    for entry in entries {
        match entry {
            Ok(path) => files.push(path.to_string_lossy().into_owned()),
            Err(error) => {
                return Err(
                    make_error(
                        &format!("Failed to read import file matching '{}'.", pattern),
                        Some(&error.to_string())
                    )
                );
            }
        }
    }

    files.sort();
    Ok(files)
}

fn import_one_file(
    dataset_transfer: &DatasetTransferService,
    filename: &str,
    username: &str,
    template: bool,
    plugin_host: &PluginHostInstance
) -> Result<(), CliError> {
    let json = std::fs
        ::read_to_string(filename)
        .map_err(|error| {
            make_error(
                &format!("Failed to read file '{}' for import on {}.", filename, timestamp_utc()),
                Some(&error.to_string())
            )
        })?;

    let value = serde_json
        ::from_str(&json)
        .map_err(|error| {
            make_error(
                &format!("Failed to parse import file '{}' on {}.", filename, timestamp_utc()),
                Some(&error.to_string())
            )
        })?;

    let _ = plugin_runtime
        ::load_domain_plugins(plugin_host)
        .map(|_| ())
        .map_err(|error| {
            log::error!(target: crate::LOGGER_TARGET, "Failed to load Domain plugins for dataset import: {}", error);
        })
        .unwrap_or(());

    dataset_transfer
        .import_dataset(username, &value, template)
        .map_err(|error| CliError::new(error.to_string(), None::<String>))
}

fn log_import_result(index: usize, filename: &str, template: bool, error: Option<&CliError>) {
    let (prefix, kind) = if template {
        (String::new(), "template")
    } else {
        (format!("{:>6}. ", index + 1), "file")
    };

    match error {
        None => {
            let message = format!("{}Imported {} '{}' successfully.", prefix, kind, filename);
            log::info!(target: crate::LOGGER_TARGET, "{}", message);
        }
        Some(error) => {
            let details = error.details.as_deref().unwrap_or_default();
            let message = format!(
                "{}Import of {} '{}' has failed - error: {}.",
                prefix,
                kind,
                filename,
                details
            );
            log::error!(target: crate::LOGGER_TARGET, "{}", message);
        }
    }
}

fn make_error(message: &str, details: Option<&str>) -> CliError {
    CliError::new(message, details.map(ToOwned::to_owned))
}

fn timestamp_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC").to_string()
}
