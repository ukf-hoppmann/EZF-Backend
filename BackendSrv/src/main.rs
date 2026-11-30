//! Entry point for the backend service CLI.
//!
//! This module:
//! - Parses and validates command-line arguments.
//! - Performs optional CLI authorization for operational commands.
//! - Prepares runtime startup dependencies.
//! - Resolves the effective system user (optionally creating/updating it).
//! - Executes import/export/database test operations.
//! - Starts the API server when requested.
//!
//! The process exits with explicit numeric exit codes to allow external tooling
//! to distinguish failure categories.

/// Successful execution.
////
/// Returned when all requested operations complete without errors.
////
/// Value: `0`.

/// System user creation or resolution failed.
///
/// Value: `1`.

/// Import operation failed.
///
/// Value: `2`.

/// Export operation failed.
///
/// Value: `3`.

/// Database connectivity test failed.
///
/// Value: `4`.

/// Application startup preparation failed.
///
/// Value: `5`.

/// API startup or API thread execution failed.
///
/// Value: `6`.

/// CLI authorization failed for an operational command.
///
/// Value: `7`.

/// CLI argument validation failed.
///
/// Value: `8`.

/// Program entrypoint.
///
/// Parses CLI arguments, delegates execution to [`run`], and terminates the
/// process with the returned exit code.

/// Executes the CLI workflow and returns a process exit code.
///
/// Execution order:
/// 1. Validate arguments.
/// 2. Authorize CLI usage for operational commands.
/// 3. Run startup preparation.
/// 4. Resolve effective user.
/// 5. Perform import/export/db-test operations.
/// 6. Start API if requested.
///
/// Returns a specific exit code for each failure category.

/// Resolves the effective username used by operations.
///
/// If `--sysuser` is set, attempts to create/update the system user and returns
/// that username. Otherwise, returns the configured default system user.
///
/// Returns an error message when system user creation fails.

/// Starts the API server thread and waits for completion.
///
/// Returns:
/// - `EXIT_SUCCESS` if the API runtime shuts down normally.
/// - `EXIT_API_START_FAILED` if startup fails, Rocket returns an error, or the API thread panics.

/// Prints a user-facing error message and optional detailed diagnostics.
///
/// The primary message is always printed. If a non-empty detailed message is
/// present, it is printed on a separate line.
use clap::Parser;
use ApplicationConfig::MainConfig;
use Infrastructure::{ MainSetup::prepare_startup, UserIdentity };
use UserApi::ApiHelper::{ ApiStartUp, AppState::AppState };
use PluginHost::PluginHostInstance::PluginHostInstance;
use std::process::Command;
use std::sync::Arc;

#[cfg(target_os = "linux")]
const LOGGER_TARGET: &str = "unix";
#[cfg(target_os = "macos")]
const LOGGER_TARGET: &str = "macos";
#[cfg(target_os = "windows")]
const LOGGER_TARGET: &str = "windows";

mod args;
mod cli_auth;
mod functions;
mod plugin_host_config;

const EXIT_SUCCESS: i32 = 0;
const EXIT_SYSTEM_USER_FAILED: i32 = 1;
const EXIT_IMPORT_FAILED: i32 = 2;
const EXIT_EXPORT_FAILED: i32 = 3;
const EXIT_DBTEST_FAILED: i32 = 4;
const EXIT_PREPARE_FAILED: i32 = 5;
const EXIT_API_START_FAILED: i32 = 6;
const EXIT_CLI_AUTH_FAILED: i32 = 7;
const EXIT_CLI_ARGUMENTS_INVALID: i32 = 8;
const EXIT_CATALOG_FAILED: i32 = 9;
const EXIT_PLUGIN_SHUTDOWN_FAILED: i32 = 10;

#[tokio::main]
async fn main() {
    let exit_code = run(args::Args::parse()).await;
    std::process::exit(exit_code);
}

async fn run(args: args::Args) -> i32 {
    if let Err(message) = args.validate() {
        eprintln!("Invalid CLI arguments: {message}");
        return EXIT_CLI_ARGUMENTS_INVALID;
    }

    if args.has_operational_command() {
        if let Err(error) = cli_auth::authorize(&args) {
            eprintln!("CLI authorization failed: {error}");
            return EXIT_CLI_AUTH_FAILED;
        }
    }

    // One explicit plugin-host instance is created at the application composition root and
    // shared by startup, CLI operations, and (when requested) the Rocket API.
    let plugin_host_config = match plugin_host_config::from_environment() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("Plugin host configuration failed: {error}");
            return EXIT_PREPARE_FAILED;
        }
    };
    let plugin_host = Arc::new(PluginHostInstance::new(plugin_host_config));

    let main_config = match prepare_startup(plugin_host.as_ref()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("Preparing failed: {error:?}");
            return EXIT_PREPARE_FAILED;
        }
    };

    // CLI operations use the same explicitly owned host that API mode would receive. Unlike the
    // API lifecycle fairing, the CLI has no shutdown callback; unload explicitly before exit.
    let operation_exit_code = run_after_startup(args, main_config, Arc::clone(&plugin_host)).await;
    match shutdown_cli_plugin_workers(plugin_host.as_ref()) {
        Ok(()) => operation_exit_code,
        Err(error) => {
            eprintln!("Plugin worker shutdown failed: {error}");
            if operation_exit_code == EXIT_SUCCESS {
                EXIT_PLUGIN_SHUTDOWN_FAILED
            } else {
                // Preserve the original command failure while making cleanup failure visible.
                operation_exit_code
            }
        }
    }
}

async fn run_after_startup(
    args: args::Args,
    main_config: MainConfig,
    plugin_host: Arc<PluginHostInstance>
) -> i32 {
    let username = match resolve_user_name(&args, &main_config, Arc::clone(&plugin_host)) {
        Ok(username) => username,
        Err(message) => {
            eprintln!("{message}");
            return EXIT_SYSTEM_USER_FAILED;
        }
    };

    let mut exit_code = EXIT_SUCCESS;

    if args.import_path.is_some() {
        match functions::import_files(&args, &username, Arc::clone(&plugin_host)) {
            Ok(()) => println!("Successfully imported file(s) for user: {username}"),
            Err(error) => {
                print_error("Import error", &error);
                exit_code = EXIT_IMPORT_FAILED;
            }
        }
    }

    if args.export_path.is_some() {
        match functions::export_files(&args, &username, Arc::clone(&plugin_host)) {
            None => println!("Successfully exported file(s) from user: {username}"),
            Some(error) => {
                print_error("Export error", &error);
                exit_code = EXIT_EXPORT_FAILED;
            }
        }
    }

    if args.dbtest {
        if functions::test_database_connection(plugin_host.as_ref()) {
            println!("DB connection test successfully done.");
        } else {
            eprintln!("DB connection test has failed.");
            exit_code = EXIT_DBTEST_FAILED;
        }
    }

    if args.plugins_catalog {
        match functions::get_plugins_catalog(plugin_host.as_ref()) {
            Ok(c) => println!("<{:?}> plugin manifests successfully read", c),
            Err(error) => {
                print_error("Catalog error", &error);
                exit_code = EXIT_CATALOG_FAILED;
            }
        }
    }

    if args.should_start_api() {
        return start_api(args.swagger, main_config, plugin_host);
    }

    exit_code
}

/// Gracefully shuts down every plugin worker started by a standalone CLI operation.
///
/// IDs are unloaded in reverse registration order: CLI flows typically register the database
/// provider first and domain plugins afterward, so reverse order stops dependants before their
/// provider. Every worker is attempted even when one unload fails.
fn shutdown_cli_plugin_workers(plugin_host: &PluginHostInstance) -> Result<(), String> {
    let plugin_ids = plugin_host.loaded_plugin_ids();
    if plugin_ids.is_empty() {
        log::debug!(target: LOGGER_TARGET, "CLI_PLUGIN_SHUTDOWN_SKIP reason=no_registered_plugins");
        return Ok(());
    }

    log::info!(
        target: LOGGER_TARGET,
        "CLI_PLUGIN_SHUTDOWN_BEGIN registered_plugins={}",
        plugin_ids.len(),
    );
    let result = unload_plugins_in_reverse_registration_order(plugin_ids, |id| {
        log::info!(target: LOGGER_TARGET, "CLI_PLUGIN_UNLOAD_BEGIN plugin_id={}", id);
        match plugin_host.unload_plugin(id) {
            Ok(()) => {
                log::info!(target: LOGGER_TARGET, "CLI_PLUGIN_UNLOAD_COMPLETE plugin_id={}", id);
                Ok(())
            }
            Err(error) => {
                log::error!(
                    target: LOGGER_TARGET,
                    "CLI_PLUGIN_UNLOAD_FAILURE plugin_id={} error={}",
                    id,
                    error,
                );
                Err(error)
            }
        }
    });

    match &result {
        Ok(()) => log::info!(target: LOGGER_TARGET, "CLI_PLUGIN_SHUTDOWN_COMPLETE"),
        Err(error) =>
            log::error!(target: LOGGER_TARGET, "CLI_PLUGIN_SHUTDOWN_INCOMPLETE errors={}", error),
    }
    result
}

fn unload_plugins_in_reverse_registration_order<E: std::fmt::Display>(
    mut plugin_ids: Vec<i64>,
    mut unload: impl FnMut(i64) -> Result<(), E>
) -> Result<(), String> {
    plugin_ids.sort_unstable_by(|left, right| right.cmp(left));
    let mut failures = Vec::new();
    for id in plugin_ids {
        if let Err(error) = unload(id) {
            failures.push(format!("plugin id {id}: {error}"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

fn resolve_user_name(
    args: &args::Args,
    config: &MainConfig,
    plugin_host: Arc<PluginHostInstance>
) -> Result<String, String> {
    if args.sysuser {
        let username = functions::create_system_user(config, plugin_host)?;
        println!("System user successfully created/updated: {username}");
        return Ok(username);
    }

    Ok(config.systemuser.clone())
}

fn start_api(swagger: bool, config: MainConfig, plugin_host: Arc<PluginHostInstance>) -> i32 {
    let backend_version = match read_backend_version_from_current_executable() {
        Ok(version) => version,
        Err(error) => {
            eprintln!("Failed to determine backend version: {error}");
            return EXIT_API_START_FAILED;
        }
    };

    let user_service = UserIdentity::build_service_with_host(Arc::clone(&plugin_host));
    let config = std::sync::Arc::new(config);
    let app_state = AppState::from_shared_config_with_plugin_host(
        config,
        user_service,
        plugin_host,
        backend_version
    );

    match ApiStartUp::startApi(swagger, app_state) {
        Ok(api_thread) =>
            match api_thread.join() {
                Ok(Ok(())) => EXIT_SUCCESS,
                Ok(Err(error)) => {
                    eprintln!("API runtime terminated with an error: {error}");
                    EXIT_API_START_FAILED
                }
                Err(_) => {
                    eprintln!("API thread terminated with a panic.");
                    EXIT_API_START_FAILED
                }
            }
        Err(e) => {
            eprintln!("Failed to start API: {e}");
            EXIT_API_START_FAILED
        }
    }
}

fn read_backend_version_from_current_executable() -> Result<String, String> {
    let executable = std::env
        ::current_exe()
        .map_err(|error| {
            format!("could not resolve the running BackendSrv executable: {error}")
        })?;

    let output = Command::new(&executable)
        .arg("-V")
        .output()
        .map_err(|error| {
            format!("could not execute '{}' with -V: {error}", executable.display())
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(
            format!(
                "'{} -V' exited with {}: {}",
                executable.display(),
                output.status,
                stderr.trim()
            )
        );
    }

    let version = String::from_utf8(output.stdout).map_err(|error|
        format!("BackendSrv -V returned invalid UTF-8: {error}")
    )?;
    if version.trim().is_empty() {
        return Err("BackendSrv -V returned an empty version string".to_owned());
    }

    let number_only = format!(
        "v{}",
        version.split_once(' ').unwrap_or_else(|| {
            panic!("Unexpected version format: {}", version);
        }).1
    );

    Ok(number_only)
}

fn print_error(prefix: &str, error: &functions::CliError) {
    eprintln!("{}: {}", prefix, error.message);

    if let Some(details) = error.details.as_deref() {
        if !details.is_empty() {
            eprintln!("{details}");
        }
    }
}

#[cfg(test)]
mod cli_shutdown_tests {
    use super::unload_plugins_in_reverse_registration_order;

    #[test]
    fn cli_shutdown_unloads_in_reverse_registration_order_and_attempts_every_plugin() {
        let mut attempted = Vec::new();
        let result = unload_plugins_in_reverse_registration_order(vec![10, 12, 11], |id| {
            attempted.push(id);
            if id == 11 {
                Err("fixture unload failure")
            } else {
                Ok(())
            }
        });

        assert_eq!(attempted, vec![12, 11, 10]);
        assert_eq!(result.unwrap_err(), "plugin id 11: fixture unload failure");
    }

    #[test]
    fn cli_shutdown_with_no_plugins_is_a_successful_noop() {
        let mut attempted = Vec::new();
        let result = unload_plugins_in_reverse_registration_order(Vec::new(), |id| {
            attempted.push(id);
            Ok::<(), &'static str>(())
        });

        assert!(result.is_ok());
        assert!(attempted.is_empty());
    }
}
