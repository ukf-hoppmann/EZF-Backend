//! This module provides functionality for establishing a connection to a Microsoft SQL Server database
//! using configuration parameters and environment variables. It defines the `DbConnection` struct,
//! which manages the connection state and implements the necessary traits for thread safety.
//!
//! # Features
//! - Reads database connection parameters from a configuration struct and optional placeholder files.
//! - Supports different TLS encryption levels for the connection.
//! - Utilizes the `tiberius` crate for SQL Server connectivity and `welds_connections` for connection pooling.
//! - Handles SQL Server authentication and allows for certificate trust configuration.
//!
//! # Structs
//! - `DbConnection`: Represents the state of the database connection and provides an asynchronous method
//!   to establish a connection using the provided configuration.
//!
//! # Usage
//! Use the `establish_connection` async method on a `DbConnection` instance to create a new pooled
//! SQL Server client based on the provided configuration.
//!
//! # Errors
//! Returns a `welds_connections::Error` if the connection could not be established.
#![allow(non_snake_case)]

#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlConnection {
    extern crate odbc;
    use crate::Database::{
        DATABASENAME,
        DBSERVER,
        //DatabaseAuth,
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

            // Using the builder method to construct the options.
            let mut tb_config = tiberius::Config::new();

            tb_config.host(db_server);
            tb_config.port(db_port.parse::<u16>().unwrap_or(1433));
            tb_config.database(db_database_name);

            // tb_config.encryption(encryptionlevel);

            // // // on production, it is not a good idea to do this
            // tb_config.trust_cert();
            // tb_config.instance_name(db_database_name);

            // // Using SQL Server authentication.
            // let result = match &config.auth_type.to_uppercase().parse::<DatabaseAuth>() {
            //     Ok(DatabaseAuth::AUTO) => {
            //         tb_config.authentication(
            //             AuthMethod::sql_server(db_user.to_uppercase(), db_password)
            //         );

            //         let result = welds::connections::mssql::MssqlClient::new(tb_config, poolsize);
            //     }
            //     Ok(DatabaseAuth::SERVER) => {
            //         tb_config.authentication(
            //             AuthMethod::sql_server(db_user.to_uppercase(), db_password)
            //         );
            //     }
            //     Ok(DatabaseAuth::NTLM) => {
            //         tb_config.authentication(AuthMethod::windows(db_user, db_password));
            //     }
            //     Err(_) => {
            //         tb_config.authentication(
            //             AuthMethod::sql_server(db_user.to_uppercase(), db_password)
            //         );
            //     }
            // };
            tb_config.authentication(AuthMethod::sql_server(db_user.to_uppercase(), db_password));
            //tb_config.authentication(AuthMethod::windows(db_user, db_password));
            tb_config.encryption(encryptionlevel);

            // // on production, it is not a good idea to do this
            tb_config.trust_cert();
            tb_config.instance_name(db_database_name);

            let result = welds::connections::mssql::MssqlClient::new(tb_config, poolsize);
            result
        }
    }
}
