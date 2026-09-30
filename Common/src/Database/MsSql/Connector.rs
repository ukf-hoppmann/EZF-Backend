/// MSSQL connection and pool lifecycle management.
///
/// The connection state owns the single long-lived `MssqlClient` instance used
/// by Common. Cloning that client reuses its underlying connection pool; a new
/// pool is only created when no pool is currently registered.

#[cfg(feature = "db_mssql")]
mod implementation {

    use std::path::PathBuf;
    use std::sync::{Mutex, OnceLock};

    use tiberius::{AuthMethod, Config as TiberiusConfig, EncryptionLevel};
    use welds_connections::mssql::MssqlClient;

    use crate::Database::{
        check_connection,
        DatabaseAuth,
        DATABASENAME,
        DBSERVER,
        MsSql::Config::MsSqlConfig::Config,
        PASSWORD,
        USERNAME,
    };

    #[derive(Default)]
    pub(crate) struct MssqlConnectionState {
        pub(crate) client: Option<MssqlClient>,
    }

    fn state() -> &'static Mutex<MssqlConnectionState> {
        static INSTANCE: OnceLock<Mutex<MssqlConnectionState>> = OnceLock::new();
        INSTANCE.get_or_init(|| Mutex::new(MssqlConnectionState::default()))
    }

    pub(crate) fn establish_connector(
        config: &Config
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        let mut state = state().lock().map_err(|error|
            welds_connections::Error::JsonParseError("Mutex".to_string(), error.to_string())
        )?;

        if let Some(client) = state.client.as_ref() {
            crate::Logging::Logger::Log::Dump(
                "MSSQL connector reused from existing connection pool",
                crate::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Debug,
                &[]
            );
            return Ok(client.clone());
        }

        crate::Logging::Logger::Log::Dump(
            "MSSQL connector -> creating connection pool",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[]
        );

        let client = match async_std::task::block_on(create_mssql_connection(config)) {
            Ok(client) => client,
            Err(error) => {
                crate::Logging::Logger::Log::Dump(
                    "MSSQL connector -> connection pool creation/validation failed: {}",
                    crate::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&error.to_string()]
                );
                return Err(error);
            }
        };

        state.client = Some(client.clone());
        crate::Logging::Logger::Log::Dump(
            "MSSQL connector -> connection pool ready",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[]
        );

        Ok(client)
    }

    pub(crate) fn remove_connector() -> anyhow::Result<(), String> {
        let mut state = state().lock().map_err(|error| error.to_string())?;
        let had_client = state.client.take().is_some();

        crate::Logging::Logger::Log::Dump(
            "MSSQL connector -> pool released (active: {})",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[&had_client.to_string()]
        );

        Ok(())
    }

    pub(crate) fn is_connected() -> bool {
        state()
            .lock()
            .map(|state| state.client.is_some())
            .unwrap_or(false)
    }

    async fn create_mssql_connection(
        config: &Config
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        let pool_size = config.max_poolsize;

        let encryption_level = match config.tls {
            0 => EncryptionLevel::Off,
            1 => EncryptionLevel::On,
            2 => EncryptionLevel::NotSupported,
            3 => EncryptionLevel::Required,
            value => {
                return Err(welds_connections::Error::Tiberius(
                    tiberius::error::Error::Tls(format!(
                        "Invalid TLS mode {}, valid values are 0, 1, 2 and 3",
                        value
                    )),
                ));
            }
        };

        let port = if config.port.trim().is_empty() {
            1433
        } else {
            config.port.trim().parse::<u16>().map_err(|_| {
                welds_connections::Error::Tiberius(tiberius::error::Error::Routing {
                    host: config.dbserver.clone(),
                    port: 1433,
                })
            })?
        };

        let placeholder_file = PathBuf::from(&config.placeholderinifile);

        let resolve = |
            placeholder,
            configured_value: &str,
            field_name: &str
        | -> anyhow::Result<String, welds_connections::Error> {
            crate::Helper::Functions::getsubsituteplaceholder(
                placeholder_file.clone(),
                placeholder,
                configured_value,
            )
            .map(|value| value.to_string())
            .map_err(|_| {
                let message: &'static str = Box::leak(
                    format!(
                        "Config value {} could not be solved",
                        field_name
                    )
                    .into_boxed_str(),
                );
                welds_connections::Error::Tiberius(
                    tiberius::error::Error::Conversion(std::borrow::Cow::Borrowed(message)),
                )
            })
        };

        let db_user = resolve(USERNAME, &config.user, "user")?;
        let db_password = resolve(PASSWORD, &config.password, "password")?;
        let db_server = resolve(DBSERVER, &config.dbserver, "dbserver")?;
        let db_name = resolve(DATABASENAME, &config.database_name, "database_name")?;

        let auth_type = config
            .auth_type
            .trim()
            .to_ascii_uppercase()
            .parse::<DatabaseAuth>()
            .map_err(|_| {
                welds_connections::Error::Tiberius(tiberius::error::Error::Gssapi(
                    format!(
                        "Unknown authenication type {} for database",
                        config.auth_type
                    ),
                ))
            })?;

        let mut base_config = TiberiusConfig::new();
        base_config.host(&db_server);
        base_config.port(port);
        base_config.database(&db_name);
        base_config.encryption(encryption_level);
        base_config.trust_cert();

        let attempts: Vec<(&'static str, AuthMethod)> = match auth_type {
            DatabaseAuth::AUTO => vec![
                (
                    "SQL-Server-Authentifizierung",
                    AuthMethod::sql_server(db_user.as_str(), db_password.as_str()),
                ),
                (
                    "NTLM",
                    AuthMethod::windows(db_user.as_str(), db_password.as_str()),
                ),
            ],
            DatabaseAuth::SERVERAUTH => vec![(
                "SQL-Server-Authentifizierung",
                AuthMethod::sql_server(db_user.as_str(), db_password.as_str()),
            )],
            DatabaseAuth::NTLM => vec![(
                "NTLM",
                AuthMethod::windows(db_user.as_str(), db_password.as_str()),
            )],
        };

        let mut failures = Vec::with_capacity(attempts.len());

        for (auth_name, auth_method) in attempts {
            let mut attempt_config = base_config.clone();
            attempt_config.authentication(auth_method);

            let client = match MssqlClient::new(attempt_config, pool_size) {
                Ok(client) => client,
                Err(error) => {
                    failures.push(format!(
                        "{auth_name}: Pool could not be created: {error}"
                    ));
                    continue;
                }
            };

            match check_connection(&client).await {
                Ok(()) => return Ok(client),
                Err(error) => failures.push(format!(
                    "{auth_name}: Connection validation failed: {error}"
                )),
            }
        }

        let message: &'static str = Box::leak(
            format!(
                "No MSSQL connection could be established: {}",
                failures.join(" | ")
            )
            .into_boxed_str(),
        );

        Err(welds_connections::Error::Tiberius(
            tiberius::error::Error::Protocol(std::borrow::Cow::Borrowed(message)),
        ))
    }
}

#[cfg(feature = "db_mssql")]
pub(crate) use implementation::{establish_connector, is_connected, remove_connector};
