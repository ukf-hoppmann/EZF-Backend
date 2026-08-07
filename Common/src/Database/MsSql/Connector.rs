#![allow(non_snake_case)]

/// Establishes a connection to a Microsoft SQL Server database.
///
/// This method creates and configures a connection to an MS SQL database based on the provided
/// configuration. It handles placeholder substitution for sensitive credentials and server details
/// from an INI file, supports multiple authentication methods (SQL Server, Windows/NTLM, or AUTO),
/// and configures TLS encryption levels.
///
/// # Arguments
///
/// * `&self` - A reference to the `DbConnection` struct.
/// * `config: &Config` - A reference to the MS SQL configuration containing:
///   - `port`: The database server port
///   - `max_poolsize`: Maximum connection pool size
///   - `tls`: Encryption level (0=Off, 1=On, 2=NotSupported, 3=Required)
///   - `user`: Database username (may contain placeholder)
///   - `password`: Database password (may contain placeholder)
///   - `dbserver`: Database server address (may contain placeholder)
///   - `database_name`: Database name (may contain placeholder)
///   - `placeholderinifile`: Path to INI file for placeholder substitution
///   - `auth_type`: Authentication method (AUTO, SERVER, NTLM)
///
/// # Returns
///
/// * `anyhow::Result<MssqlClient, welds_connections::Error>` - On success, returns an `MssqlClient`
///   configured with connection pooling. On failure, returns a `welds_connections::Error`.
///
/// # Behavior
///
/// - Loads environment variables from `.env` file if present
/// - Substitutes placeholders in credentials and connection details from the INI file
/// - For AUTO authentication: attempts SQL Server authentication first, falls back to Windows authentication
/// - For SERVER authentication: uses SQL Server credentials only
/// - For NTLM authentication: uses Windows credentials
/// - Trusts self-signed certificates and sets instance name to database name
///
/// # Errors
///
/// Returns an error if:
/// - Connection pool creation fails
/// - Invalid port number is provided (defaults to 1433)
/// - Authentication fails for the specified method
#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlConnection {
    extern crate odbc;
    use crate::Database::{
        DATABASENAME,
        DBSERVER,
        DatabaseAuth,
        MsSql::Config::MsSqlConfig::Config,
        PASSWORD,
        USERNAME,
    };
    use std::path::PathBuf;
    use tiberius::AuthMethod;
    use welds_connections::mssql::MssqlClient;

    #[derive(Default)]
    pub(crate) struct DbConnection {
        pub(crate) connected: bool,
    }

    impl DbConnection {
        pub(crate) async fn establish_connection(
            &self,
            config: &Config
        ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
            dotenvy::dotenv().ok();

            let db_port = &config.port;
            let poolsize = config.max_poolsize;

            let encryptionlevel;
            match config.tls {
                0 => {
                    encryptionlevel = tiberius::EncryptionLevel::Off;
                }
                1 => {
                    encryptionlevel = tiberius::EncryptionLevel::On;
                }
                2 => {
                    encryptionlevel = tiberius::EncryptionLevel::NotSupported;
                }
                3 => {
                    encryptionlevel = tiberius::EncryptionLevel::Required;
                }
                _ => {
                    encryptionlevel = tiberius::EncryptionLevel::NotSupported;
                }
            }

            let mut db_user = "";
            let ref userResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                USERNAME,
                &config.user
            );

            if let Ok(user) = userResult {
                db_user = user;
            }

            let mut db_password = "";
            let ref pwdResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                PASSWORD,
                &config.password
            );

            if let Ok(pwd) = pwdResult {
                db_password = pwd;
            }

            let mut db_server = "";
            let ref serverResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                DBSERVER,
                &config.dbserver
            );

            if let Ok(server) = serverResult {
                db_server = server;
            }

            let mut db_database_name = "";
            let ref databaseNameResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                DATABASENAME,
                &config.database_name
            );
            if let Ok(databaseName) = databaseNameResult {
                db_database_name = databaseName;
            }

            let mut tb_config = tiberius::Config::new();

            tb_config.host(db_server);
            tb_config.port(db_port.parse::<u16>().unwrap_or(1433));
            tb_config.database(db_database_name);

            tb_config.encryption(encryptionlevel);

            tb_config.trust_cert();
            tb_config.instance_name(db_database_name);

            let result = match &config.auth_type.to_uppercase().parse::<DatabaseAuth>() {
                Ok(DatabaseAuth::AUTO) => {
                    tb_config.authentication(
                        AuthMethod::sql_server(db_user.to_uppercase(), db_password)
                    );

                    let connection_result = welds::connections::mssql::MssqlClient::new(
                        tb_config.clone(),
                        poolsize
                    );
                    let result = match connection_result {
                        Ok(client) => Ok(client),
                        Err(_) => {
                            tb_config.authentication(AuthMethod::windows(db_user, db_password));
                            welds::connections::mssql::MssqlClient::new(tb_config, poolsize)
                        }
                    };
                    result
                }
                Ok(DatabaseAuth::SERVERAUTH) => {
                    tb_config.authentication(
                        AuthMethod::sql_server(db_user.to_uppercase(), db_password)
                    );
                    welds::connections::mssql::MssqlClient::new(tb_config, poolsize)
                }
                Ok(DatabaseAuth::NTLM) => {
                    tb_config.authentication(AuthMethod::windows(db_user, db_password));
                    welds::connections::mssql::MssqlClient::new(tb_config, poolsize)
                }
                Err(_) => { Err(welds_connections::Error::PoolError) }
            };

            result
        }
    }
}
