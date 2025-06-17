//! Main entry point for the EZF-Backend service.
//!
//! This module handles command-line argument parsing, system user creation, file loading, and API server startup.
//!
//! # Modules
//! - `args`: Command-line argument parsing.
//! - `Common::Helper::Functions`: Utility functions for file reading and string conversion.
//! - `Entities::Data::UserCore`: User core entity definition.
//! - `Infrastructure::MainSetup`: Startup preparation and configuration management.
//! - `UserApi::ApiHelper`: API startup and processing helpers.
//!
//! # Functions
//! - `createSystemUser`: Creates a system user based on configuration or defaults, persists it, and returns success status.
//! - `loadFiles`: Loads and processes JSON files from a directory or file list for a given user.
//! - `main`: Parses arguments, prepares startup, manages user creation, file loading, and API server startup.
//!
//! # Usage
//! Run the binary with appropriate command-line arguments to create a system user, load files, or start the API server.
//!
//! # Exit Codes
//! - `0`: Success
//! - `1`: Failed to create system user
//! - `2`: Failed to load files
//! - `3`: Startup preparation failed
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
    // Prepare the startup process, which may include loading configurations, initializing services, etc.
    if result.is_ok() {
        let mut username = String::default();
        if args.sysuser {
            // If the system user flag is set, create a system user.
            if functions::createSystemUser(&mut username) {
                println!("System user created: {}", username);
            } else {
                exitcode = 1;
                println!("Error: Failed to create system user.");
            }
        } else {
            username = MainConfigFactory::getConfig().systemuser.to_string();
        }

        if args.path.is_some() {
            // If a path is specified, load files from the given directory or file list.
            if functions::loadFiles(&args, &username) {
                println!("Successfully loaded file(s) for user: {}", username);
            } else {
                exitcode = 2;
            }
        }

        if args.dbtest {
            if functions::testDbConnection() {
                println!("DB connection test sucessfully done.");
            } else {
                exitcode = 3;
                println!("DB connection test has been failed.");
            }
        }

        if !args.dbtest && !args.sysuser && !args.dir && !args.template && args.path.is_none() {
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
