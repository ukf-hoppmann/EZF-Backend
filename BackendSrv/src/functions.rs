use crate::args::Args;
use glob::glob;
use std::sync::Mutex;
use Common::{
    Database::testConnection,
    Helper::Functions::{readfiletostring, to_static_str},
};
use Entities::Data::{Error::ErrorData, UserCore::UserCore};
use Infrastructure::MainSetup::MainConfigFactory;
use UserApi::ApiHelper::ApiCalls::{
    processInitUsergroupsConfiguration, processLoader, processSystemtUser,
};

/// Creates a system user with a username composed of two parts separated by an underscore.
/// The parts are retrieved from the main configuration's `systemuser` field, or default to "Darth" and "Vader" if not present.
/// The function constructs a `UserCore` object, serializes it to JSON, and attempts to persist it using `processSystemtUser`.
///
/// # Arguments
/// * `username` - A mutable reference to a `String` that will be set to the generated username.
///
/// # Returns
/// * `bool` - Returns `true` if the user was successfully persisted, `false` otherwise.
pub(crate) fn createSystemUser(username: &mut String) -> Result<(), String> {
    let mainConfig = MainConfigFactory::getConfig();
    let sysUser = Common::User::SYSSUSER.split_once('_').unwrap_or((
        to_static_str("test".to_string()),
        to_static_str("generator".to_string()),
    ));
    let userparams = mainConfig.systemuser.split_once('_').unwrap_or((
        to_static_str(sysUser.0.to_string()),
        to_static_str(sysUser.1.to_string()),
    ));

    *username = format!("{}_{}", userparams.0.to_string(), userparams.1.to_string());
    let user = UserCore {
        id: uuid::Uuid::new_v4().to_string(),
        user_id: String::default(),
        user_name: username.clone(),
        first_name: userparams.0.to_string(),
        last_name: userparams.1.to_string(),
        api_key: None,
    };

    let userAsJson = serde_json::to_string(&user).unwrap();
    let persistingResult = processSystemtUser(username, &userAsJson);
    if persistingResult.is_err() {
        return Err(persistingResult.err().unwrap());
    }
    Ok(())
}

/// Initializes user groups by processing the user groups configuration.
/// This function reads the user groups configuration and persists it.
/// If the configuration is successfully processed, it returns `Ok(())`; otherwise, it returns an `Err` with the error message.
////// # Returns
/// * `Result<(), String>` - Returns `Ok(())` if successful, or an `Err` with an error message if it fails.
pub(crate) fn initUserGroupsConfiguration() -> Result<(), String> {
    let initResult = processInitUsergroupsConfiguration();
    if initResult.is_err() {
        return Err(initResult.err().unwrap());
    }
    Ok(())
}

/// Loads JSON files specified by the provided arguments and processes each file's content.
/// If `args.dir` is true, all `.json` files in the specified directory are loaded; otherwise, the files are loaded from a comma-separated list.
/// Each file is read and deserialized, and then processed using the `processLoader` function.
///
/// # Arguments
/// * `args` - Reference to `Args` containing the path and directory flag.
/// * `username` - The username to be used during processing.
///
/// # Returns
/// * `bool` - Returns `true` if all files were processed successfully, `false` otherwise.
pub(crate) fn loadFiles(args: &Args, username: &str) -> Option<ErrorData> {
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

    let mut result = None;
    let locker = Mutex::new(innerLoaderFiles);

    for index in 0..loaderfiles.len() {
        let innerLockedFiles = locker.lock().unwrap();
        let readResult = readfiletostring(innerLockedFiles.files.get(index).unwrap());
        if readResult.is_ok() {
            let valueResult = serde_json::from_str(readResult.as_ref().unwrap());
            result = match valueResult {
                Ok(value) => processLoader(username, &value, args.template),
                Err(e) => Some(ErrorData::new(
                    &format!(
                        "{} on {}.",
                        "Failed to load file into database",
                        chrono::Utc::now()
                            .format("%Y-%m-%dT%H:%M:%S UTC")
                            .to_string()
                    ),
                    Some(&e.to_string()),
                )),
            };
            if result.is_some() {
                break;
            }
        }
    }

    result
}

pub(crate) fn testDatabaseConnection() -> bool {
    let mut result = false;
    let path = UseCases::GetPluginDatabaseConfigPath(
        &Infrastructure::Datasource::KindOfDatabase::MolgenDB.to_string(),
    );
    let absolute_path = path.join(Infrastructure::Datasource::PLUGIN_CONFIGFILE.to_string());
    let configfile = absolute_path.to_str().unwrap().to_string();

    let readResult = readfiletostring(&configfile);
    if let Ok(json) = readResult.as_ref() {
        let ref path = std::path::PathBuf::from(&configfile)
            .parent()
            .unwrap()
            .to_string_lossy()
            .to_string();
        result = testConnection(path, json);
    }

    result
}
