#![allow(non_snake_case)]

/// The main entry point for the EZF-Backend server application.
///
/// This function performs the following steps:
/// 1. Parses command-line arguments using `clap`.
/// 2. Prepares the application startup by initializing configuration and infrastructure.
/// 3. Handles system user creation or update if the `--sysuser` flag is provided.
/// 4. Initializes user group configuration if user group support is enabled and the `--usergroups` flag is set.
/// 5. Imports files for a user if the `--importPath` argument is provided.
/// 6. Exports files for a user if the `--exportPath` argument is provided.
/// 7. Tests the database connection if the `--dbtest` flag is set.
/// 8. Starts the API server if no other operation is requested.
/// 9. Sets an appropriate exit code based on the success or failure of each operation.
///
/// # Exit Codes
/// * `0` - Success
/// * `1` - System user or user group configuration error
/// * `2` - Import error
/// * `3` - Export error
/// * `4` - Database connection test failed
/// * `5` - Startup preparation failed
///
/// # Arguments
/// None directly. Command-line arguments are parsed via `clap`.
///
/// # Async
/// This function is asynchronous and uses the Tokio runtime.
///
/// # Panics
/// The function will exit the process with the corresponding exit code on error.
use clap::Parser;
use Infrastructure::MainSetup::{prepareStartup, MainConfigFactory};
use UserApi::ApiHelper::ApiStartUp;

mod args;
mod functions;

#[tokio::main]
async fn main() {
    let mut exitcode = 0;
    let args = args::Args::parse();

    let result = prepareStartup();
    let ref config = MainConfigFactory::getConfig();

    if result.is_ok() {
        let mut username = String::default();
        if args.sysuser {
            let sysUserResult = functions::createSystemUser(&mut username);
            if sysUserResult.is_ok() {
                println!("System user sucessfully created/updated: {}", username);
            } else {
                exitcode = 1;
                println!("{}", sysUserResult.as_ref().err().unwrap());
            }
        } else {
            username = config.systemuser.to_string();
        }

        if config.usergroupsupport && args.usergroups {
            let usergroupsConfig = functions::initUserGroupsConfiguration(&username);
            if usergroupsConfig.is_ok() {
                println!("Usergroups successfully created.");
            } else {
                exitcode = 1;
                println!("{}", usergroupsConfig.as_ref().err().unwrap());
            }

            if config.usergroupsimulation.is_some() {
                println!("User group simulation is switched on!");
            } else {
                println!("User group simulation is switched off!");
            }
        }

        if args.importPath.is_some() {
            let loadResult = functions::importFiles(&args, &username);
            if loadResult {
                println!("Successfully imported file(s) for user: {}", username);
            } else {
                exitcode = 2;
            }
        }

        if args.exportPath.is_some() {
            let loadResult = functions::exportFiles(&args, &username);
            if loadResult.is_none() {
                println!("Successfully exported file(s) from user: {}", username);
            } else {
                let error = loadResult.unwrap();
                println!(
                    "Export error: {}\n{}",
                    error.userMessage,
                    error.detailedMessage.as_ref().unwrap_or(&"".to_string())
                );

                exitcode = 3;
            }
        }

        if args.dbtest {
            if functions::testDatabaseConnection() {
                println!("DB connection test sucessfully done.");
            } else {
                exitcode = 4;
                println!("DB connection test has been failed.");
            }
        }

        if !args.dbtest
            && !args.sysuser
            && !args.dir
            && !args.usergroups
            && !args.template
            && args.importPath.is_none()
            && args.exportPath.is_none()
        {
            let apiThread = ApiStartUp::startApi();
            let _ = apiThread.unwrap().join();
        }
    } else {
        exitcode = 5;
        println!("Preparing failed: {:?}", result.err());
    }

    std::process::exit(exitcode);
}
