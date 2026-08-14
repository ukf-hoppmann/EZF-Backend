//! Main entry point for the EZF backend service.
//!
//! Exit codes:
//! * 0 - success
//! * 1 - system user creation/update failed
//! * 2 - import failed
//! * 3 - export failed
//! * 4 - database connection test failed
//! * 5 - startup preparation failed
//! * 6 - API startup failed
//! * 7 - CLI authorization failed
//! * 8 - invalid CLI argument combination

use clap::Parser;
use Infrastructure::MainSetup::{ prepareStartup, MainConfigFactory };
use UserApi::ApiHelper::ApiStartUp;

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

    if let Err(error) = prepareStartup() {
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
    match ApiStartUp::startApi(swagger) {
        Some(api_thread) =>
            match api_thread.join() {
                Ok(()) => EXIT_SUCCESS,
                Err(_) => {
                    eprintln!("API thread terminated with a panic.");
                    EXIT_API_START_FAILED
                }
            }
        None => {
            eprintln!("Failed to start API thread.");
            EXIT_API_START_FAILED
        }
    }
}

fn print_error(prefix: &str, error: &Entities::Data::Error::ErrorData) {
    eprintln!("{}: {}", prefix, error.userMessage);

    if let Some(details) = error.detailedMessage.as_deref() {
        if !details.is_empty() {
            eprintln!("{details}");
        }
    }
}
