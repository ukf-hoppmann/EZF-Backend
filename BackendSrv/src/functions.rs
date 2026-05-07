use crate::args::Args;
use glob::glob;
use std::sync::Mutex;
use Common::{ Database::testConnection, Helper::Functions::{ readfiletostring, to_static_str } };
use Entities::Data::{ Error::ErrorData, UserCore::UserCore };
use Infrastructure::MainSetup::MainConfigFactory;
use UserApi::ApiHelper::ApiCalls::{
    processExporter,
    processImporter,
    processInitUsergroupsConfiguration,
    processSystemtUser,
};

pub(crate) fn createSystemUser(username: &mut String) -> Result<(), String> {
    let mainConfig = MainConfigFactory::getConfig();
    let sysUser = Common::User::SYSSUSER
        .split_once('_')
        .unwrap_or((to_static_str("test".to_string()), to_static_str("generator".to_string())));
    let userparams = mainConfig.systemuser
        .split_once('_')
        .unwrap_or((to_static_str(sysUser.0.to_string()), to_static_str(sysUser.1.to_string())));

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
        return Err(persistingResult.err().unwrap().userMessage);
    }
    Ok(())
}

pub(crate) fn initUserGroupsConfiguration(username: &str) -> Result<(), String> {
    let initResult = processInitUsergroupsConfiguration(username);
    if initResult.is_err() {
        return Err(initResult.err().unwrap().userMessage);
    }
    Ok(())
}

pub(crate) fn exportFiles(args: &Args, username: &str) -> Option<ErrorData> {
    let path = args.exportPath.as_ref().unwrap().to_path_buf();
    let result = match processExporter(username, &path, args.template) {
        Some(error) =>
            Some(
                ErrorData::new(
                    &format!(
                        "{} on {}.",
                        "Failed to export file(s) from database",
                        chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC").to_string()
                    ),
                    error.detailedMessage.as_ref()
                )
            ),
        None => None,
    };

    result
}

pub(crate) fn importFiles(args: &Args, username: &str) -> bool {
    let mut importFiles = Vec::new();
    let path = args.importPath.as_ref().unwrap().to_path_buf();
    if args.dir {
        let absolute_path = path.join("*.json");
        let files = glob(absolute_path.as_path().as_os_str().to_str().unwrap()).unwrap();
        for file in files {
            if file.is_ok() {
                importFiles.push(
                    to_static_str(file.as_ref().unwrap().to_string_lossy().to_string())
                );
            }
        }
    } else {
        importFiles = path
            .as_os_str()
            .to_str()
            .unwrap()
            .split(',')
            .map(|s| to_static_str(s.to_string()))
            .collect::<Vec<_>>();
    }

    struct InnerImportFiles {
        files: Vec<&'static str>,
    }
    let innerImportFiles = InnerImportFiles {
        files: importFiles.clone(),
    };

    let mut isOk = true;
    let mut result;
    let locker = Mutex::new(innerImportFiles);

    for index in 0..importFiles.len() {
        let innerImportFiles = locker.lock().unwrap();
        let filename = innerImportFiles.files.get(index).unwrap();
        let readResult = readfiletostring(filename);
        result = match readResult {
            Ok(_) => {
                let valueResult = serde_json::from_str(readResult.as_ref().unwrap());
                result = match valueResult {
                    Ok(value) => processImporter(username, &value, args.template),
                    Err(e) =>
                        Some(
                            ErrorData::new(
                                &format!(
                                    "Failed to parse import file '{}' on {}.",
                                    filename,
                                    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC").to_string()
                                ),
                                Some(&e.to_string())
                            )
                        ),
                };
                result
            }
            Err(error) =>
                Some(
                    ErrorData::new(
                        &format!(
                            "Failed to read file '{}' for import on {}.",
                            filename,
                            chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC").to_string()
                        ),
                        Some(&error.to_string())
                    )
                ),
        };

        let ref mut kind_of_file_string = String::default();
        let kindOfFiles: (&str, &str) = if args.template {
            (&kind_of_file_string, "template")
        } else {
            *kind_of_file_string = format!("{:>6}. ", index + 1);
            (&kind_of_file_string, "file")
        };

        if result.is_none() {
            let fmt = format!(
                "{}Imported {} '{}' successfully.",
                kindOfFiles.0,
                kindOfFiles.1,
                &filename
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Info,
                &[&fmt]
            );
        } else {
            isOk = false;
            let fmt = format!(
                "{}Import of {} '{}' has failed - error: {}.",
                kindOfFiles.0,
                kindOfFiles.1,
                &filename,
                result.as_ref().unwrap().detailedMessage.as_ref().unwrap_or(&"".to_string())
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&fmt]
            );
        }
        if !isOk {
            break;
        }
    }

    isOk
}

pub(crate) fn testDatabaseConnection() -> bool {
    let mut result = false;
    let path = UseCases::GetPluginDatabaseConfigPath(
        &Infrastructure::Datasource::KindOfDatabase::MolgenDB.to_string()
    );
    let absolute_path = path.join(Infrastructure::Datasource::PLUGIN_CONFIGFILE.to_string());
    let configfile = absolute_path.to_str().unwrap().to_string();

    let readResult = readfiletostring(&configfile);
    if let Ok(json) = readResult.as_ref() {
        let ref path = std::path::PathBuf
            ::from(&configfile)
            .parent()
            .unwrap()
            .to_string_lossy()
            .to_string();
        result = testConnection(path, json);
    }

    result
}
