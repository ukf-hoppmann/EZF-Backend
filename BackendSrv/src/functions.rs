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
/// with a fallback to `Common::User::SYSSUSER` and finally `("test", "generator")` if parsing fails.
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
use Common::{
    Helper::Functions::readfiletostring,
    Logging::{ LogConstants::LOGGERDEF, Logger::Log },
};
use UseCases::PatientManager::Domain::UserCore::UserCore;
use ApplicationConfig::MainConfigFactory;
use PluginHost::Factory;
use UserApi::ApiHelper::ApiCalls::{
    processDatasetExporter,
    processDatasetImporter,
    processSystemtUser,
};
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


pub(crate) fn create_system_user() -> Result<String, String> {
    let main_config = MainConfigFactory::get_config();
    let fallback_user = Common::User::SYSSUSER.split_once('_').unwrap_or(("test", "generator"));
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

    let user_as_json = serde_json
        ::to_string(&user)
        .map_err(|error| format!("Failed to serialize system user: {error}"))?;

    let patient_manager = Infrastructure::PatientManager::build_service();
    processSystemtUser(&patient_manager, &username, &user_as_json, &main_config.systemuser).map_err(
        |error| match error.detailedMessage {
            Some(details) if !details.is_empty() => format!("{}: {}", error.userMessage, details),
            _ => error.userMessage,
        }
    )?;
    Ok(username)
}

pub(crate) fn export_files(args: &Args, username: &str) -> Option<CliError> {
    let Some(path) = args.export_path.as_ref() else {
        return Some(
            make_error(
                "Export path is missing.",
                Some("Use --export <directory> to specify the target directory.")
            )
        );
    };

    let plugin_path = ApplicationConfig::plugin_root_dir();
    let _ = Factory::load_plugins_with_policy(
        &plugin_path,
        Factory::PluginLoadPolicy::optional_all()
    )
        .map(|_| ())
        .map_err(|error| {
            Common::Logging::Logger::Log::Dump(
                "Failed to load plugins from '{}': {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&plugin_path, &error.to_string()]
            );
        })
        .unwrap_or(());

    processDatasetExporter(username, path, args.template).map(|error| {
        make_error(
            &format!("Failed to export file(s) from database on {}.", timestamp_utc()),
            error.detailedMessage.as_deref()
        )
    })
}

pub(crate) fn import_files(args: &Args, username: &str) -> Result<(), CliError> {
    let files = import_file_list(args)?;

    if files.is_empty() {
        Log::Dump("No import files found.", LOGGERDEF, log::LevelFilter::Warn, &[]);
        return Ok(());
    }

    for (index, filename) in files.iter().enumerate() {
        let result = import_one_file(filename, username, args.template);
        log_import_result(index, filename, args.template, result.as_ref().err());
        result?;
    }

    Ok(())
}

pub(crate) fn test_database_connection() -> bool {
    match Infrastructure::Datasource::DatabaseExecutor::test_connection() {
        Ok(()) => {
            Log::Dump(
                "Database capability connectivity test succeeded",
                LOGGERDEF,
                log::LevelFilter::Info,
                &[]
            );
            true
        }
        Err(error) => {
            Log::Dump(
                "Database capability connectivity test failed: {}",
                LOGGERDEF,
                log::LevelFilter::Error,
                &[&error]
            );
            false
        }
    }
}

pub(crate) fn get_plugins_catalog() -> Result<usize, CliError> {
    let plugin_path = ApplicationConfig::plugin_root_dir();
    let has_catalog = Factory::load_plugins_with_policy(
        &plugin_path,
        Factory::PluginLoadPolicy::optional_all()
    ).map(|report| report.loaded_count());

    has_catalog.map_err(|error| {
        make_error("Failed to load plugins for catalog.", Some(&error.to_string()))
    })?;

    let mut count = 0;
    let catalog = Factory::plugin_catalog();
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

fn import_one_file(filename: &str, username: &str, template: bool) -> Result<(), CliError> {
    let json = readfiletostring(filename).map_err(|error| {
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

    let plugin_path = ApplicationConfig::plugin_root_dir();
    let _ = Factory::load_plugins_with_policy(
        &plugin_path,
        Factory::PluginLoadPolicy::optional_all()
    )
        .map(|_| ())
        .map_err(|error| {
            Common::Logging::Logger::Log::Dump(
                "Failed to load plugins from '{}': {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&plugin_path, &error.to_string()]
            );
        })
        .unwrap_or(());

    match processDatasetImporter(username, &value, template) {
        Some(error) => Err(CliError::new(error.userMessage, error.detailedMessage)),
        None => Ok(()),
    }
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
            Log::Dump("{}", LOGGERDEF, log::LevelFilter::Info, &[&message]);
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
            Log::Dump("{}", LOGGERDEF, log::LevelFilter::Error, &[&message]);
        }
    }
}

fn make_error(message: &str, details: Option<&str>) -> CliError {
    CliError::new(message, details.map(ToOwned::to_owned))
}

fn timestamp_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC").to_string()
}
