//! MolgenDB-local MSSQL connector and pool lifecycle.

use std::path::PathBuf;
use std::sync::{ Mutex, OnceLock };

use tiberius::{ AuthMethod, Config as TiberiusConfig, EncryptionLevel };
use welds::Client;
use welds_connections::mssql::MssqlClient;

use super::Config;

const USERNAME: &str = "USERNAME";
const PASSWORD: &str = "PASSWORD";
const DBSERVER: &str = "DBSERVER";
const DATABASENAME: &str = "DATABASENAME";

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum DatabaseAuth {
    Auto,
    ServerAuth,
    Ntlm,
}

impl std::str::FromStr for DatabaseAuth {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_uppercase().as_str() {
            "AUTO" => Ok(Self::Auto),
            "SERVERAUTH" => Ok(Self::ServerAuth),
            "NTLM" => Ok(Self::Ntlm),
            value => Err(format!("Unknown authentication type {value}")),
        }
    }
}

#[derive(Default)]
struct ConnectionState {
    client: Option<MssqlClient>,
}

fn state() -> &'static Mutex<ConnectionState> {
    static INSTANCE: OnceLock<Mutex<ConnectionState>> = OnceLock::new();
    INSTANCE.get_or_init(|| Mutex::new(ConnectionState::default()))
}

pub(crate) fn establish_connector(
    config: &Config
) -> anyhow::Result<MssqlClient, welds_connections::Error> {
    let mut state = state()
        .lock()
        .map_err(|error|
            welds_connections::Error::JsonParseError("Mutex".to_string(), error.to_string())
        )?;

    if let Some(client) = state.client.as_ref() {
        Common::Logging::Logger::Log::Dump(
            "MolgenDB MSSQL connector reused from existing connection pool",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[]
        );
        return Ok(client.clone());
    }

    Common::Logging::Logger::Log::Dump(
        "MolgenDB MSSQL connector -> creating connection pool",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[]
    );

    let client = match async_std::task::block_on(create_mssql_connection(config)) {
        Ok(client) => client,
        Err(error) => {
            Common::Logging::Logger::Log::Dump(
                "MolgenDB MSSQL connector -> connection pool creation/validation failed: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&error.to_string()]
            );
            return Err(error);
        }
    };

    state.client = Some(client.clone());
    Common::Logging::Logger::Log::Dump(
        "MolgenDB MSSQL connector -> connection pool ready",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[]
    );

    Ok(client)
}

pub(crate) fn remove_connector() -> anyhow::Result<(), String> {
    let mut state = state()
        .lock()
        .map_err(|error| error.to_string())?;
    let had_client = state.client.take().is_some();

    Common::Logging::Logger::Log::Dump(
        "MolgenDB MSSQL connector -> pool released (active: {})",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&had_client.to_string()]
    );

    Ok(())
}

async fn check_connection(client: &MssqlClient) -> Result<(), welds_connections::Error> {
    client.execute("SELECT 1;", &[]).await.map(|_| ())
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
            return Err(
                welds_connections::Error::Tiberius(
                    tiberius::error::Error::Tls(
                        format!("Invalid TLS mode {value}, valid values are 0, 1, 2 and 3")
                    )
                )
            );
        }
    };

    let port = if config.port.trim().is_empty() {
        1433
    } else {
        config.port
            .trim()
            .parse::<u16>()
            .map_err(|_| {
                welds_connections::Error::Tiberius(tiberius::error::Error::Routing {
                    host: config.dbserver.clone(),
                    port: 1433,
                })
            })?
    };

    let placeholder_file = PathBuf::from(&config.placeholderinifile);

    let resolve = |
        placeholder: &str,
        configured_value: &str,
        field_name: &str
    | -> anyhow::Result<String, welds_connections::Error> {
        Common::Helper::Functions
            ::getsubsituteplaceholder(placeholder_file.clone(), placeholder, configured_value)
            .map(|value| value.to_string())
            .map_err(|_| {
                let message: &'static str = Box::leak(
                    format!("Config value {field_name} could not be solved").into_boxed_str()
                );
                welds_connections::Error::Tiberius(
                    tiberius::error::Error::Conversion(std::borrow::Cow::Borrowed(message))
                )
            })
    };

    let db_user = resolve(USERNAME, &config.user, "user")?;
    let db_password = resolve(PASSWORD, &config.password, "password")?;
    let db_server = resolve(DBSERVER, &config.dbserver, "dbserver")?;
    let db_name = resolve(DATABASENAME, &config.database_name, "database_name")?;

    let auth_type = config.auth_type
        .parse::<DatabaseAuth>()
        .map_err(|error| {
            welds_connections::Error::Tiberius(tiberius::error::Error::Gssapi(error))
        })?;

    let mut base_config = TiberiusConfig::new();
    base_config.host(&db_server);
    base_config.port(port);
    base_config.database(&db_name);
    base_config.encryption(encryption_level);
    base_config.trust_cert();

    let attempts: Vec<(&'static str, AuthMethod)> = match auth_type {
        DatabaseAuth::Auto =>
            vec![
                (
                    "SQL-Server-Authentifizierung",
                    AuthMethod::sql_server(db_user.as_str(), db_password.as_str()),
                ),
                ("NTLM", AuthMethod::windows(db_user.as_str(), db_password.as_str()))
            ],
        DatabaseAuth::ServerAuth =>
            vec![(
                "SQL-Server-Authentifizierung",
                AuthMethod::sql_server(db_user.as_str(), db_password.as_str()),
            )],
        DatabaseAuth::Ntlm =>
            vec![("NTLM", AuthMethod::windows(db_user.as_str(), db_password.as_str()))],
    };

    let mut failures = Vec::with_capacity(attempts.len());

    for (auth_name, auth_method) in attempts {
        let mut attempt_config = base_config.clone();
        attempt_config.authentication(auth_method);

        let client = match MssqlClient::new(attempt_config, pool_size) {
            Ok(client) => client,
            Err(error) => {
                failures.push(format!("{auth_name}: Pool could not be created: {error}"));
                continue;
            }
        };

        match check_connection(&client).await {
            Ok(()) => {
                return Ok(client);
            }
            Err(error) =>
                failures.push(format!("{auth_name}: Connection validation failed: {error}")),
        }
    }

    let message: &'static str = Box::leak(
        format!(
            "No MSSQL connection could be established: {}",
            failures.join(" | ")
        ).into_boxed_str()
    );

    Err(
        welds_connections::Error::Tiberius(
            tiberius::error::Error::Protocol(std::borrow::Cow::Borrowed(message))
        )
    )
}
