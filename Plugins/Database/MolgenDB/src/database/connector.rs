//! MolgenDB-local MSSQL connector and pool lifecycle.

use std::path::PathBuf;
use std::sync::Mutex;

use tiberius::{ AuthMethod, Config as TiberiusConfig, EncryptionLevel };
use welds::Client;
use welds_connections::mssql::MssqlClient;

use super::{ resolve_placeholder, Config };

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

/// Owns the MSSQL pool for exactly one `MolgenDb` plugin instance.
///
/// Keeping the mutex here (rather than in a process-wide static) ensures that independently
/// loaded plugin hosts cannot accidentally reuse or close one another's database pool.
#[derive(Default)]
pub(crate) struct MssqlConnector {
    state: Mutex<ConnectionState>,
}

impl MssqlConnector {
    pub(crate) fn establish(
        &self,
        config: &Config
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        let mut state = self.state
            .lock()
            .map_err(|error|
                welds_connections::Error::JsonParseError("Mutex".to_string(), error.to_string())
            )?;

        if let Some(client) = state.client.as_ref() {
            log::debug!(target: "MolgenDB", "MolgenDB MSSQL connector reused from existing connection pool");
            return Ok(client.clone());
        }

        log::info!(target: "MolgenDB", "MolgenDB MSSQL connector -> creating connection pool");

        let client = match async_std::task::block_on(create_mssql_connection(config)) {
            Ok(client) => client,
            Err(error) => {
                log::error!(
                    target: "MolgenDB",
                    "MolgenDB MSSQL connector -> connection pool creation/validation failed: {}",
                    error
                );
                return Err(error);
            }
        };

        state.client = Some(client.clone());
        log::info!(target: "MolgenDB", "MolgenDB MSSQL connector -> connection pool ready");

        Ok(client)
    }

    pub(crate) fn remove(&self) -> anyhow::Result<(), String> {
        let mut state = self.state
            .lock()
            .map_err(|error| error.to_string())?;
        let had_client = state.client.take().is_some();

        log::info!(
            target: "MolgenDB",
            "MolgenDB MSSQL connector -> pool released (active: {})",
            had_client
        );

        Ok(())
    }
}

fn placeholder_resolution_error(
    field_name: &str,
    error: impl std::fmt::Display
) -> welds_connections::Error {
    let message = format!("Config value {field_name} could not be solved: {error}");
    welds_connections::Error::Tiberius(
        tiberius::error::Error::Conversion(std::borrow::Cow::Owned(message))
    )
}

fn no_mssql_connection_error(failures: &[String]) -> welds_connections::Error {
    let message = format!("No MSSQL connection could be established: {}", failures.join(" | "));
    welds_connections::Error::Tiberius(
        tiberius::error::Error::Protocol(std::borrow::Cow::Owned(message))
    )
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
        resolve_placeholder(&placeholder_file, placeholder, configured_value).map_err(|error| {
            placeholder_resolution_error(field_name, error)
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

    Err(no_mssql_connection_error(&failures))
}

#[cfg(test)]
mod tests {
    use super::{ no_mssql_connection_error, placeholder_resolution_error };
    use std::borrow::Cow;

    #[test]
    fn placeholder_error_owns_its_dynamic_message() {
        let error = placeholder_resolution_error("user", "missing placeholder");
        match error {
            welds_connections::Error::Tiberius(
                tiberius::error::Error::Conversion(Cow::Owned(message)),
            ) => assert_eq!(message, "Config value user could not be solved: missing placeholder"),
            other => panic!("expected an owned configuration error message, got {other:?}"),
        }
    }

    #[test]
    fn connection_failure_error_owns_its_combined_message() {
        let failures = vec![
            "SQL-Server-Authentifizierung: unavailable".to_owned(),
            "NTLM: unavailable".to_owned()
        ];
        let error = no_mssql_connection_error(&failures);
        match error {
            welds_connections::Error::Tiberius(
                tiberius::error::Error::Protocol(Cow::Owned(message)),
            ) =>
                assert_eq!(
                    message,
                    "No MSSQL connection could be established: SQL-Server-Authentifizierung: unavailable | NTLM: unavailable"
                ),
            other => panic!("expected an owned connection error message, got {other:?}"),
        }
    }
}

#[cfg(test)]
mod instance_tests {
    use super::MssqlConnector;

    #[test]
    fn connector_instances_do_not_share_the_pool_mutex() {
        let first = MssqlConnector::default();
        let second = MssqlConnector::default();

        let _first_guard = first.state.lock().unwrap();
        assert!(second.state.try_lock().is_ok());
    }
}
