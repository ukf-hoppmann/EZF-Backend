#![allow(non_snake_case)]

/// A struct that represents an owned, mutable path on the filesystem.
///
/// `PathBuf` is the mutable counterpart to [`std::path::Path`], and is used to build and manipulate filesystem paths.
/// It is platform-independent and handles differences between Unix and Windows path conventions.
///
/// # Examples
///
/// ```
/// use std::path::PathBuf;
///
/// let mut path = PathBuf::from("/home/user");
/// path.push("documents");
/// assert_eq!(path, PathBuf::from("/home/user/documents"));
/// ```
///
/// # See also
/// - [`std::path::Path`]: an immutable reference to a path.
/// - [`PathBuf` documentation](https://doc.rust-lang.org/std/path/struct.PathBuf.html)
use std::path::PathBuf;
use tiberius::AuthMethod;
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
    pub(crate) async fn establish_connection(
        &self,
        config: &super::Config::Config,
    ) -> anyhow::Result<MssqlClient, Error> {
        dotenvy::dotenv().ok();

        let db_port = &config.port;

        let encryptionlevel;
        match config.tls {
            0 => encryptionlevel = tiberius::EncryptionLevel::Off,
            1 => encryptionlevel = tiberius::EncryptionLevel::On,
            2 => encryptionlevel = tiberius::EncryptionLevel::NotSupported,
            3 => encryptionlevel = tiberius::EncryptionLevel::Required,
            _ => encryptionlevel = tiberius::EncryptionLevel::NotSupported,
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

        // let db_url = format!(
        //     //"server=localhost;user id={};password={};database={};TrustServerCertificate={};",
        //     "server={},{};user id={};password={};database={};TrustServerCertificate=true;",
        //     db_server, db_port, db_user, db_password, db_database_name
        // );

        // static CONN_STR_PORT: Lazy<String> = Lazy::new(|| {
        //     "server=tcp:127.0.0.1,1433;user id=sa;password=!Th1515V3ryStr0ng!;database=molgendb;Encrypt=false".to_owned()
        // });

        // let mut config = Config::from_ado_string(&CONN_STR_PORT)?;
        // config.encryption(tiberius::EncryptionLevel::NotSupported);

        // let tcp = async_std::net::TcpStream::connect(config.get_addr())
        //     .await
        //     .unwrap();

        // let no = tcp.set_nodelay(true).unwrap();

        // // Connect to SQL Server
        // let client = tiberius::Client::connect(config, tcp).await?;
        // println!("Successfully connected to server.");

        // client.close().await?;

        // Using the builder method to construct the options.
        let mut config = tiberius::Config::new();

        config.host(db_server);
        config.port(db_port.parse::<u16>().unwrap());
        config.database(db_database_name);

        // // Using SQL Server authentication.
        config.authentication(AuthMethod::sql_server(db_user.to_uppercase(), db_password));
        config.encryption(encryptionlevel);

        // // on production, it is not a good idea to do this
        config.trust_cert();
        config.instance_name(db_database_name);
        //config.readonly(true);

        // let tcp = async_std::net::TcpStream::connect(config.get_addr())
        //     .await
        //     .unwrap();

        // tcp.set_nodelay(true);

        // let mut client = tiberius::Client::connect(config, tcp).await?;

        // let mut select = Query::new("SELECT * FROM PATIENTS");

        // let stream = select.query(&mut client).await?;

        // let rows = stream.into_first_result().await?;

        // let rt = tokio::runtime::Runtime::new().unwrap();
        // let _entered = rt.enter();

        // let mgr = bb8_tiberius::ConnectionManager::new(config);
        // let pool = welds_connections::mssql::pool::Pool::new(mgr);
        // Ok(MssqlClient { pool })

        // let mgr = bb8_tiberius::ConnectionManager::build(db_url.as_str()).unwrap();
        // let pool = bb8::Pool::builder().max_size(2).build(mgr).await.unwrap();
        // let mut client = pool.get_owned().await.unwrap();
        // let s = client.execute(query, params);
        let result = welds::connections::mssql::MssqlClient::new(config);
        result
    }
}
