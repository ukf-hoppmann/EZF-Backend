#![allow(non_snake_case)]

use std::sync::Mutex;

/// Represents the command-line arguments for the application.
///
/// This struct is typically used to parse and store the arguments
/// provided by the user when running the program. It is imported
/// from the `args` module within the current crate.
use crate::args::Args;
use clap::Parser;
use glob::glob;
use Common::Helper::Functions::{readfiletostring, to_static_str};
use Entities::Data::UserCore::UserCore;
use Infrastructure::MainSetup::{prepareStartup, MainConfigFactory};
use UserApi::ApiHelper::{
    ApiCalls::{processLoader, processPersistUser},
    ApiStartUp,
};

pub(crate) mod args;

fn createSystemUser(username: &mut String) -> bool {
    let mainConfig = MainConfigFactory::getConfig();
    let userparams = mainConfig.systemuser.split_once('_').unwrap_or((
        to_static_str("Darth".to_string()),
        to_static_str("Vader".to_string()),
    ));

    *username = format!("{}_{}", userparams.0.to_string(), userparams.1.to_string());
    let user = UserCore {
        id: uuid::Uuid::new_v4().to_string(),
        user_id: String::default(),
        user_name: username.clone(),
        first_name: userparams.0.to_string(),
        last_name: userparams.1.to_string(),
    };

    let userAsJson = serde_json::to_string(&user).unwrap();
    let persistingResult = processPersistUser(username, &userAsJson, true);
    persistingResult.is_ok()
}

fn loadFiles(args: &Args, username: &str) -> bool {
    let mut loaderfiles = Vec::new();
    let path = args.path.as_ref().unwrap().to_path_buf();
    if args.dir {
        let absolute_path = path.join("*.json");
        let files = glob(absolute_path.as_path().as_os_str().to_str().unwrap()).unwrap();
        for file in files {
            if file.is_ok() {
                loaderfiles.push(to_static_str(
                    file.as_ref().unwrap().to_string_lossy().to_string(),
                ));
            }
        }
    } else {
        loaderfiles = path
            .as_os_str()
            .to_str()
            .unwrap()
            .split(',')
            .map(|s| to_static_str(s.to_string()))
            .collect::<Vec<_>>();
    }

    struct InnerLoaderFiles {
        files: Vec<&'static str>,
    }
    let innerLoaderFiles = InnerLoaderFiles {
        files: loaderfiles.clone(),
    };

    let mut result = false;
    let locker = Mutex::new(innerLoaderFiles);

    for index in 0..loaderfiles.len() {
        let innerLockedFiles = locker.lock().unwrap();
        let readResult = readfiletostring(innerLockedFiles.files.get(index).unwrap());
        if readResult.is_ok() {
            let valueResult = serde_json::from_str(readResult.as_ref().unwrap());
            result = match valueResult {
                Ok(value) => processLoader(username, &value, args.template),
                Err(_) => false,
            };
            if !result {
                break;
            }
        }
    }

    result
}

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
            if createSystemUser(&mut username) {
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
            if loadFiles(&args, &username) {
                println!("Successfully loaded file(s) for user: {}", username);
            } else {
                exitcode = 1;
                println!("Error: Failed to load files for user: {}", username);
            }
        }

        if !args.sysuser && !args.dir && !args.template && args.path.is_none() {
            // If no specific action is requested, start the API server.
            let apiThread = ApiStartUp::startApi();
            let _ = apiThread.unwrap().join();
        }
    } else {
        // If the startup preparation failed, print the error and set exit code.
        exitcode = 1;
        println!("Preparing failed: {:?}", result.err());
    }

    std::process::exit(exitcode);
}
