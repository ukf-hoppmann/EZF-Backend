//! # EZF-Backend Main Entry Point
//!
//! This is the main entry point for the EZF-Backend server application.
//!
//! ## Overview
//! The application performs the following high-level tasks based on command-line arguments:
//! - Prepares the startup environment (configuration, services, etc.).
//! - Optionally creates or updates a system user if the `--sysuser` flag is set.
//! - Optionally initializes user group configurations if the `--usergroups` flag is set.
//! - Optionally loads files for a user if a path is specified via the `--path` argument.
//! - Optionally tests the database connection if the `--dbtest` flag is set.
//! - If no specific action is requested, starts the API server.
//!
//! ## Command-Line Arguments
//! Arguments are parsed using the `clap` crate and defined in the `args` module.
//!
//! ## Exit Codes
//! - `0`: Success
//! - `1`: System user or user group configuration error
//! - `2`: File loading error
//! - `3`: Database connection test failed
//! - `4`: Startup preparation failed
//!
//! ## Modules Used
//! - `args`: Command-line argument parsing
//! - `functions`: Helper functions for user, group, file, and database operations
//! - `Infrastructure::MainSetup`: Startup preparation and configuration
//! - `UserApi::ApiHelper`: API server startup
//!
//! ## Asynchronous Runtime
//! The application uses the Tokio async runtime (`#[tokio::main]`).
//!
//! ## Error Handling
//! Errors are printed to the console and the process exits with the appropriate exit code.
#![allow(non_snake_case)]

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

    // Prepare the startup process, which may include loading configurations, initializing services, etc.
    if result.is_ok() {
        let mut username = String::default();
        if args.sysuser {
            // If the system user flag is set, create a system user.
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
            // If the user groups flag is set, initialize user groups.
            let usergroupsConfig = functions::initUserGroupsConfiguration();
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

        if args.path.is_some() {
            // If a path is specified, load files from the given directory or file list.
            let loadResult = functions::loadFiles(&args, &username);
            if loadResult.is_none() {
                println!("Successfully loaded file(s) for user: {}", username);
            } else {
                let error = loadResult.unwrap();
                println!(
                    "Loader error: {}\n{}",
                    error.userMessage,
                    error.detailedMessage.as_ref().unwrap_or(&"".to_string())
                );

                exitcode = 2;
            }
        }

        if args.dbtest {
            if functions::testDatabaseConnection() {
                println!("DB connection test sucessfully done.");
            } else {
                exitcode = 3;
                println!("DB connection test has been failed.");
            }
        }

        if !args.dbtest
            && !args.sysuser
            && !args.dir
            && !args.usergroups
            && !args.template
            && args.path.is_none()
        {
            // If no specific action is requested, start the API server.
            let apiThread = ApiStartUp::startApi();
            let _ = apiThread.unwrap().join();
        }
    } else {
        // If the startup preparation failed, print the error and set exit code.
        exitcode = 4;
        println!("Preparing failed: {:?}", result.err());
    }

    std::process::exit(exitcode);
}
