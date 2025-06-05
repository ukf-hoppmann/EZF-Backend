#![allow(non_snake_case)]

/// Prepares the startup process for the application by initializing necessary infrastructure components.
///
/// This function is typically called at the beginning of the application's lifecycle to set up
/// configurations, services, and other dependencies required for the application to run.
///
/// # Examples
///
/// ```rust
/// Infrastructure::MainSetup::prepareStartup();
/// ```
///
/// # Errors
///
/// This function may return an error if any of the required components fail to initialize.
///
/// # Panics
///
/// The function may panic if called in an invalid state or if critical resources are unavailable.
use clap::Parser;
use Common::Helper::Functions::{readfiletostring, to_static_str};
use Entities::Data::UserCore::UserCore;
use Infrastructure::MainSetup::{prepareStartup, MainConfigFactory};
use UserApi::ApiHelper::{
    ApiCalls::{processPersistUser, processProcessesTemplateLoader},
    ApiStartUp,
};

pub(crate) mod args;

fn createSystemUser(username: &mut String) -> bool {
    let mainConfig = MainConfigFactory::getConfig();
    let userparams = mainConfig.systemuser.split_once('_').unwrap_or((
        to_static_str("Darth".to_string()),
        to_static_str("Vader".to_string()),
    ));

    let user = UserCore {
        id: uuid::Uuid::new_v4().to_string(),
        user_id: String::default(),
        user_name: format!("{}_{}", userparams.0.to_string(), userparams.1.to_string()),
        first_name: userparams.0.to_string(),
        last_name: userparams.1.to_string(),
    };

    *username = user.user_name.clone();
    let userAsJson = serde_json::to_string(&user).unwrap();
    let persistingResult = processPersistUser(username, &userAsJson, true);
    persistingResult.is_ok()
}

#[tokio::main]
async fn main() {
    let mut exitcode = 0;
    let args = args::Args::parse();
    let mut username = String::default();

    let result = prepareStartup();
    let hasCreated = createSystemUser(&mut username);

    if hasCreated && result.is_ok() {
        if args.loaderfile.is_some() {
            let loaderfile = args.loaderfile.as_ref().unwrap().as_path();
            let readResult = readfiletostring(loaderfile);
            if readResult.is_ok() {
                let value = serde_json::from_str(readResult.as_ref().unwrap()).unwrap();
                if !hasCreated || !processProcessesTemplateLoader(&username, &value) {
                    exitcode = 1;
                    println!("Error: Failed to process the loader data.");
                } else {
                    println!(
                        "Successfully processed the loader data for user: {}",
                        username
                    );
                }
            }
        } else {
            let apiThread = ApiStartUp::startApi();
            let _ = apiThread.unwrap().join();
        }
    } else {
        exitcode = 1;
        println!("Preparing failed: {:?}", result.err());
    }

    std::process::exit(exitcode);
}
