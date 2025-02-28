#![allow(non_snake_case)]

use std::path::PathBuf;
use welds_connections::{mssql::MssqlClient, Error};

/// Struct for the database connection
#[derive(Default)]
pub(crate) struct DbConnection {
    pub(crate) connected: bool,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for DbConnection {}
unsafe impl Sync for DbConnection {}

impl DbConnection {
    /// Function that implement struct DbConnection to read the URL from the configuration adn establish the connection
    /// by calling the function establish from the singelton ConnectionFactory
    ///
    /// # Argument
    ///
    /// * `DbConnection`
    ///
    /// # Return
    ///
    /// * `Ok(con)` - as a `MysqlConnection`
    /// * `Err("Could not connect to database")` - if the connection to the database failed
    pub(crate) async fn establish_connection(&self) -> anyhow::Result<MssqlClient, Error> {
        dotenvy::dotenv().ok();

        let result = super::ConfigFactory::get();
        if let Ok(config) = result {
            let db_port = config.port;

            let encryptionlevel;
            // match config.tls {
            //     0 => encryptionlevel = tiberius::EncryptionLevel::Off,
            //     1 => encryptionlevel = tiberius::EncryptionLevel::On,
            //     2 => encryptionlevel = tiberius::EncryptionLevel::NotSupported,
            //     3 => encryptionlevel = tiberius::EncryptionLevel::Required,
            //     _ => encryptionlevel = tiberius::EncryptionLevel::NotSupported,
            // }
            match config.tls {
                0 => encryptionlevel = "True",
                1 => encryptionlevel = "True",
                2 => encryptionlevel = "False",
                3 => encryptionlevel = "True",
                _ => encryptionlevel = "False",
            }
            let mut db_user = "";
            let ref userResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                super::Config::USERNAME,
                &config.user,
            );

            if let Ok(user) = userResult {
                db_user = user;
            }

            let mut db_password = "";
            let ref pwdResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                super::Config::PASSWORD,
                &config.password,
            );

            if let Ok(pwd) = pwdResult {
                db_password = pwd;
            }

            let mut db_server = "";
            let ref serverResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                super::Config::DBSERVER,
                &config.dbserver,
            );

            if let Ok(server) = serverResult {
                db_server = server;
            }

            let mut db_database_name = "";
            let ref databaseNameResult = crate::Helper::Functions::getsubsituteplaceholder(
                PathBuf::from(&config.placeholderinifile),
                super::Config::DATABASENAME,
                &config.database_name,
            );
            if let Ok(databaseName) = databaseNameResult {
                db_database_name = databaseName;
            }

            let db_url = format!(
                //"server=localhost;user id={};password={};database={};TrustServerCertificate={};",
                "server={},{};user id={};password={};database={};Trusted_Connection={};",
                db_server, db_port, db_user, db_password, db_database_name, encryptionlevel
            );

            // Using the builder method to construct the options.
            // let mut config = tiberius::Config::new();

            // config.host("localhost");
            // config.port(1433);
            // config.database(db_database_name);

            // // Using SQL Server authentication.
            // config.authentication(AuthMethod::sql_server(db_user.to_uppercase(), db_password));
            // config.encryption(encryptionlevel);

            // // on production, it is not a good idea to do this
            // //config.trust_cert();
            // config.instance_name("molgendb");

            // // Taking the address from the configuration, using async-std's
            // // TcpStream to connect to the server.
            // let tcp = async_std::net::TcpStream::connect(config.get_addr())
            //     .await
            //     .unwrap();

            // // We'll disable the Nagle algorithm. Buffering is handled
            // // internally with a `Sink`.
            // tcp.set_nodelay(true);

            // // Handling TLS, login and other details related to the SQL Server.
            // let mut client = tiberius::Client::connect(config, tcp).await;
            // let result = client.is_ok();

            // Constructing a query object with one parameter annotated with `@P1`.
            // This requires us to bind a parameter that will then be used in
            // the statement.
            // let mut select = Query::new("SELECT @P1");
            // select.bind(-4i32);

            // // A response to a query is a stream of data, that must be
            // // polled to the end before querying again. Using streams allows
            // // fetching data in an asynchronous manner, if needed.
            // let stream = select.query(&mut client).await?;

            // // In this case, we know we have only one query, returning one row
            // // and one column, so calling `into_row` will consume the stream
            // // and return us the first row of the first result.
            // let row = stream.into_row().await?;

            let rt = tokio::runtime::Runtime::new().unwrap();
            let _entered = rt.enter();
            let result = welds::connections::mssql::connect(&db_url).await;
            return result;
        }

        Err(Error::PoolError)
    }
}
