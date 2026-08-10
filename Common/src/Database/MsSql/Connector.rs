#![allow(non_snake_case)]

/// Establishes a connection to a Microsoft SQL Server database with support for multiple authentication methods.
///
/// This async function attempts to create a connection pool to an MSSQL server using the provided configuration.
/// It supports multiple authentication strategies (SQL Server Authentication, NTLM, and Auto) and will try each
/// in sequence until a successful connection is established.
///
/// # Arguments
///
/// * `&self` - A reference to the DbConnection instance
/// * `config` - A reference to the MsSqlConfig containing connection parameters:
///   - `max_poolsize`: Maximum number of connections in the pool
///   - `tls`: TLS encryption level (0=Off, 1=On, 2=NotSupported, 3=Required)
///   - `port`: Server port (defaults to 1433 if empty)
///   - `placeholderinifile`: Path to placeholder configuration file
///   - `user`: Database username (may contain placeholder)
///   - `password`: Database password (may contain placeholder)
///   - `dbserver`: Server address (may contain placeholder)
///   - `database_name`: Database name (may contain placeholder)
///   - `auth_type`: Authentication method (AUTO, SERVERAUTH, or NTLM)
///
/// # Returns
///
/// * `Ok(MssqlClient)` - A successfully configured and validated MSSQL client connection pool
/// * `Err(welds_connections::Error)` - If all connection attempts fail, returns detailed error information
///   for each authentication method attempted
///
/// # Errors
///
/// Returns an error if:
/// - Invalid TLS mode is specified
/// - Port cannot be parsed as u16
/// - Configuration placeholders cannot be resolved
/// - Authentication type is unknown
/// - All authentication method attempts fail
/// - Connection validation fails for all attempts
#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlConnection {
    use std::path::PathBuf;
    use tiberius::{ AuthMethod, Config as TiberiusConfig, EncryptionLevel };
    use welds_connections::mssql::MssqlClient;

    use crate::Database::{
        DATABASENAME,
        DBSERVER,
        DatabaseAuth,
        MsSql::Config::MsSqlConfig::Config,
        PASSWORD,
        USERNAME,
        check_connection,
    };
    #[derive(Default)]
    pub(crate) struct DbConnection {
        pub(crate) connected: bool,
    }

    impl DbConnection {
        pub(crate) async fn establish_connection(
            &self,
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
                                format!("Invalid TLS mode {}, valid values are 0, 1, 2 and 3", value)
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
                placeholder,
                configured_value: &str,
                field_name: &str
            | -> anyhow::Result<String, welds_connections::Error> {
                crate::Helper::Functions
                    ::getsubsituteplaceholder(
                        placeholder_file.clone(),
                        placeholder,
                        configured_value
                    )
                    .map(|value| value.to_string())
                    .map_err(|_| {
                        let x: &'static str = Box::leak(
                            format!("Config value {} could not be solved", field_name).into_boxed_str()
                        );
                        welds_connections::Error::Tiberius(
                            tiberius::error::Error::Conversion(std::borrow::Cow::Borrowed(x))
                        )
                    })
            };

            let db_user = resolve(USERNAME, &config.user, "user")?;
            let db_password = resolve(PASSWORD, &config.password, "password")?;
            let db_server = resolve(DBSERVER, &config.dbserver, "dbserver")?;
            let db_name = resolve(DATABASENAME, &config.database_name, "database_name")?;

            let auth_type = config.auth_type
                .trim()
                .to_ascii_uppercase()
                .parse::<DatabaseAuth>()
                .map_err(|_| {
                    welds_connections::Error::Tiberius(
                        tiberius::error::Error::Gssapi(
                            format!("Unknown authenication type {} for database", config.auth_type)
                        )
                    )
                })?;

            let mut base_config = TiberiusConfig::new();

            base_config.host(&db_server);
            base_config.port(port);
            base_config.database(&db_name);
            base_config.encryption(encryption_level);

            base_config.trust_cert();

            let attempts: Vec<(&'static str, AuthMethod)> = match auth_type {
                DatabaseAuth::AUTO =>
                    vec![
                        (
                            "SQL-Server-Authentifizierung",
                            AuthMethod::sql_server(db_user.as_str(), db_password.as_str()),
                        ),
                        ("NTLM", AuthMethod::windows(db_user.as_str(), db_password.as_str()))
                    ],

                DatabaseAuth::SERVERAUTH =>
                    vec![(
                        "SQL-Server-Authentifizierung",
                        AuthMethod::sql_server(db_user.as_str(), db_password.as_str()),
                    )],

                DatabaseAuth::NTLM =>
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

                    Err(error) => {
                        failures.push(
                            format!("{auth_name}: Connection validation failed: {error}")
                        );
                    }
                }
            }

            let x: &'static str = Box::leak(
                format!(
                    "No MSSQL connection could be established: {}",
                    failures.join(" | ")
                ).into_boxed_str()
            );

            let err = welds_connections::Error::Tiberius(
                tiberius::error::Error::Protocol(std::borrow::Cow::Borrowed(x))
            );

            Err(err)
        }
    }
}
