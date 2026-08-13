//! Operational helper functions for CLI actions.

use crate::args::Args;
use Common::{
    Database::testConnection,
    Helper::Functions::readfiletostring,
    Logging::{ LogConstants::LOGGERDEF, Logger::Log },
};
use Entities::Data::{ Error::ErrorData, UserCore::UserCore };
use Infrastructure::MainSetup::MainConfigFactory;
use UserApi::ApiHelper::ApiCalls::{ processExporter, processImporter, processSystemtUser };
use glob::glob;
use std::path::Path;

pub(crate) fn create_system_user() -> Result<String, String> {
    let main_config = MainConfigFactory::get_config();
    let fallback_user = Common::User::SYSSUSER.split_once('_').unwrap_or(("test", "generator"));
    let (given_name, family_name) = main_config.systemuser.split_once('_').unwrap_or(fallback_user);

    let username = format!("{}_{}", given_name, family_name);
    let user = UserCore {
        id: uuid::Uuid::new_v4().to_string(),
        user_id: String::default(),
        user_name: username.clone(),
        first_name: given_name.to_string(),
        last_name: family_name.to_string(),
        api_key: None,
    };

    let user_as_json = serde_json
        ::to_string(&user)
        .map_err(|error| format!("Failed to serialize system user: {error}"))?;

    processSystemtUser(&username, &user_as_json).map_err(|error| error.userMessage)?;
    Ok(username)
}

pub(crate) fn export_files(args: &Args, username: &str) -> Option<ErrorData> {
    let Some(path) = args.export_path.as_ref() else {
        return Some(
            make_error(
                "Export path is missing.",
                Some("Use --export <directory> to specify the target directory.")
            )
        );
    };

    processExporter(username, path, args.template).map(|error| {
        make_error(
            &format!("Failed to export file(s) from database on {}.", timestamp_utc()),
            error.detailedMessage.as_deref()
        )
    })
}

pub(crate) fn import_files(args: &Args, username: &str) -> Result<(), ErrorData> {
    let files = import_file_list(args)?;

    if files.is_empty() {
        Log::Dump("No import files found.", LOGGERDEF, log::LevelFilter::Warn, &[]);
        return Ok(());
    }

    for (index, filename) in files.iter().enumerate() {
        let result = import_one_file(filename, username, args.template);
        log_import_result(index, filename, args.template, result.as_ref().err());
        result?;
    }

    Ok(())
}

pub(crate) fn test_database_connection() -> bool {
    let plugin_config_path = UseCases::GetPluginDatabaseConfigPath(
        &Infrastructure::Datasource::KindOfDatabase::MolgenDB.to_string()
    );
    let absolute_path = plugin_config_path.join(Infrastructure::Datasource::PLUGIN_CONFIGFILE);
    let config_file = absolute_path.to_string_lossy().into_owned();

    let json = match readfiletostring(&config_file) {
        Ok(json) => json,
        Err(error) => {
            Log::Dump(
                "Failed to read database plugin config '{}': {}",
                LOGGERDEF,
                log::LevelFilter::Error,
                &[&config_file, &error.to_string()]
            );
            return false;
        }
    };

    let Some(parent) = absolute_path.parent() else {
        Log::Dump(
            "Database plugin config has no parent directory: {}",
            LOGGERDEF,
            log::LevelFilter::Error,
            &[&config_file]
        );
        return false;
    };

    let plugin_dir = parent.to_string_lossy().into_owned();
    testConnection(&plugin_dir, &json)
}

fn import_file_list(args: &Args) -> Result<Vec<String>, ErrorData> {
    let Some(path) = args.import_path.as_ref() else {
        return Err(
            make_error(
                "Import path is missing.",
                Some("Use --import <directory-or-files> to specify import input.")
            )
        );
    };

    if args.dir {
        return collect_json_files(path);
    }

    Ok(
        path
            .to_string_lossy()
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .collect()
    )
}

fn collect_json_files(path: &Path) -> Result<Vec<String>, ErrorData> {
    let pattern = path.join("*.json").to_string_lossy().into_owned();
    let entries = glob(&pattern).map_err(|error| {
        make_error(&format!("Invalid import glob pattern '{}'.", pattern), Some(&error.to_string()))
    })?;

    let mut files = Vec::new();
    for entry in entries {
        match entry {
            Ok(path) => files.push(path.to_string_lossy().into_owned()),
            Err(error) => {
                return Err(
                    make_error(
                        &format!("Failed to read import file matching '{}'.", pattern),
                        Some(&error.to_string())
                    )
                );
            }
        }
    }

    files.sort();
    Ok(files)
}

fn import_one_file(filename: &str, username: &str, template: bool) -> Result<(), ErrorData> {
    let json = readfiletostring(filename).map_err(|error| {
        make_error(
            &format!("Failed to read file '{}' for import on {}.", filename, timestamp_utc()),
            Some(&error.to_string())
        )
    })?;

    let value = serde_json
        ::from_str(&json)
        .map_err(|error| {
            make_error(
                &format!("Failed to parse import file '{}' on {}.", filename, timestamp_utc()),
                Some(&error.to_string())
            )
        })?;

    match processImporter(username, &value, template) {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

fn log_import_result(index: usize, filename: &str, template: bool, error: Option<&ErrorData>) {
    let (prefix, kind) = if template {
        (String::new(), "template")
    } else {
        (format!("{:>6}. ", index + 1), "file")
    };

    match error {
        None => {
            let message = format!("{}Imported {} '{}' successfully.", prefix, kind, filename);
            Log::Dump("{}", LOGGERDEF, log::LevelFilter::Info, &[&message]);
        }
        Some(error) => {
            let details = error.detailedMessage.as_deref().unwrap_or_default();
            let message = format!(
                "{}Import of {} '{}' has failed - error: {}.",
                prefix,
                kind,
                filename,
                details
            );
            Log::Dump("{}", LOGGERDEF, log::LevelFilter::Error, &[&message]);
        }
    }
}

fn make_error(message: &str, details: Option<&str>) -> ErrorData {
    ErrorData {
        userMessage: message.to_string(),
        detailedMessage: details.map(ToOwned::to_owned),
    }
}

fn timestamp_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC").to_string()
}
