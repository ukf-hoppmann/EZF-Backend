#[cfg(test)]
mod database_integration_tests {
    use std::path::{ Path, PathBuf };
    use std::env;
    use std::fs;
    use std::collections::HashMap;
    use Common::Helper::Functions::getHomeDir;
    use crate::database::Config;

    type TestResult<T = ()> = anyhow::Result<T>;

    const MOLGEN_DB: &str = "MolgenDB";
    const PLUGIN_CONFIGFILE: &str = "config.json";
    const DB_INI_REQUIRED_KEYS: [&str; 4] = ["USERNAME", "PASSWORD", "DBSERVER", "DATABASENAME"];

    fn repository_root() -> PathBuf {
        Path::new(getHomeDir()).to_path_buf()
    }

    fn source_molgendb_dir() -> PathBuf {
        repository_root().join("Plugins").join("Database").join(MOLGEN_DB)
    }

    fn database_ini_path() -> PathBuf {
        env::var_os("EZF_TEST_DATABASE_INI")
            .map(PathBuf::from)
            .map(|path| {
                if path.is_absolute() { path } else { repository_root().join(path) }
            })
            .unwrap_or_else(|| source_molgendb_dir().join("database.ini"))
    }

    fn read_database_ini() -> TestResult<HashMap<String, String>> {
        let path = database_ini_path();
        let content = fs
            ::read_to_string(&path)
            .map_err(|error| anyhow::anyhow!("failed to read {}: {error}", path.display()))?;

        let values = content
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with(';'))
            .filter_map(|line| line.split_once('|'))
            .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
            .collect::<HashMap<_, _>>();

        Ok(values)
    }

    fn assert_database_ini_complete(values: &HashMap<String, String>) -> TestResult {
        for key in DB_INI_REQUIRED_KEYS {
            let value = values.get(key).map(String::as_str).unwrap_or_default();
            anyhow::ensure!(!value.trim().is_empty(), "database.ini key {key} is missing or empty");
        }
        Ok(())
    }

    fn load_mssql_config_from_database_ini() -> TestResult<Config> {
        let source_dir = source_molgendb_dir();
        let config_path = source_dir.join(PLUGIN_CONFIGFILE);
        let database_ini = database_ini_path();

        let mut config_json = serde_json::from_str::<serde_json::Value>(
            &fs
                ::read_to_string(&config_path)
                .map_err(|error|
                    anyhow::anyhow!("failed to read {}: {error}", config_path.display())
                )?
        )?;

        config_json["placeholderinifile"] = serde_json::Value::String(
            database_ini.to_string_lossy().into_owned()
        );

        let config = Config::builder()
            .read_config(&serde_json::to_string(&config_json)?)
            .map_err(|error| anyhow::anyhow!("invalid MolgenDB config: {error}"))?
            .build(None);

        Ok(config)
    }

    #[test]
    fn database_ini_contains_required_connection_keys() -> TestResult {
        let values = read_database_ini()?;
        assert_database_ini_complete(&values)
    }

    #[test]
    fn mssql_config_is_resolved_from_database_ini() -> TestResult {
        let ini_values = read_database_ini()?;
        assert_database_ini_complete(&ini_values)?;

        let config = load_mssql_config_from_database_ini()?;

        let resolved_user = Common::Helper::Functions
            ::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                "USERNAME",
                &config.user
            )
            .map_err(|_|
                anyhow::anyhow!("USERNAME placeholder could not be resolved from database.ini")
            )?;

        let resolved_server = Common::Helper::Functions
            ::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                "DBSERVER",
                &config.dbserver
            )
            .map_err(|_|
                anyhow::anyhow!("DBSERVER placeholder could not be resolved from database.ini")
            )?;

        let resolved_database = Common::Helper::Functions
            ::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                "DATABASENAME",
                &config.database_name
            )
            .map_err(|_|
                anyhow::anyhow!("DATABASENAME placeholder could not be resolved from database.ini")
            )?;

        assert_eq!(resolved_user, ini_values["USERNAME"]);
        assert_eq!(resolved_server, ini_values["DBSERVER"]);
        assert_eq!(resolved_database, ini_values["DATABASENAME"]);
        Ok(())
    }
}
