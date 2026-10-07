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
/// - `EXIT_SUCCESS` if the API thread exits normally.
/// - `EXIT_API_START_FAILED` if startup fails or the API thread panics.

/// Prints a user-facing error message and optional detailed diagnostics.
///
/// The primary message is always printed. If a non-empty detailed message is
/// present, it is printed on a separate line.
use clap::Parser;
use ApplicationConfig::MainConfigFactory;
use Infrastructure::{ MainSetup::prepare_startup, UserIdentity };
use UserApi::ApiHelper::{ ApiStartUp, AppState::AppState };
use Infrastructure::PatientManager;

#[cfg(target_os = "linux")]
const LOGGER_TARGET: &str = "unix";
#[cfg(target_os = "macos")]
const LOGGER_TARGET: &str = "macos";
#[cfg(target_os = "windows")]
const LOGGER_TARGET: &str = "windows";

mod args;
mod cli_auth;
mod functions;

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

    if let Err(error) = prepare_startup() {
        eprintln!("Preparing failed: {error:?}");
        return EXIT_PREPARE_FAILED;
    }

    let username = match resolve_user_name(&args) {
        Ok(username) => username,
        Err(message) => {
            eprintln!("{message}");
            return EXIT_SYSTEM_USER_FAILED;
        }
    };

    let mut exit_code = EXIT_SUCCESS;

    if args.import_path.is_some() {
        match functions::import_files(&args, &username) {
            Ok(()) => println!("Successfully imported file(s) for user: {username}"),
            Err(error) => {
                print_error("Import error", &error);
                exit_code = EXIT_IMPORT_FAILED;
            }
        }
    }

    if args.export_path.is_some() {
        match functions::export_files(&args, &username) {
            None => println!("Successfully exported file(s) from user: {username}"),
            Some(error) => {
                print_error("Export error", &error);
                exit_code = EXIT_EXPORT_FAILED;
            }
        }
    }

    if args.dbtest {
        if functions::test_database_connection() {
            println!("DB connection test successfully done.");
        } else {
            eprintln!("DB connection test has failed.");
            exit_code = EXIT_DBTEST_FAILED;
        }
    }

    if args.plugins_catalog {
        match functions::get_plugins_catalog() {
            Ok(c) => println!("<{:?}> plugin manifests successfully read", c),
            Err(error) => {
                print_error("Catalog error", &error);
                exit_code = EXIT_CATALOG_FAILED;
            }
        }
    }

    if args.should_start_api() {
        return start_api(args.swagger);
    }

    exit_code
}

fn resolve_user_name(args: &args::Args) -> Result<String, String> {
    if args.sysuser {
        let username = functions::create_system_user()?;
        println!("System user successfully created/updated: {username}");
        return Ok(username);
    }

    Ok(MainConfigFactory::get_config().systemuser.clone())
}

fn start_api(swagger: bool) -> i32 {
    let user_service = UserIdentity::build_service();
    let patient_manager = PatientManager::build_service();
    let config = std::sync::Arc::new(MainConfigFactory::get_config());
    let app_state = AppState::from_shared_config(config, user_service, patient_manager);

    match ApiStartUp::startApi(swagger, app_state) {
        Ok(api_thread) =>
            match api_thread.join() {
                Ok(()) => EXIT_SUCCESS,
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

fn print_error(prefix: &str, error: &functions::CliError) {
    eprintln!("{}: {}", prefix, error.message);

    if let Some(details) = error.details.as_deref() {
        if !details.is_empty() {
            eprintln!("{details}");
        }
    }
}
