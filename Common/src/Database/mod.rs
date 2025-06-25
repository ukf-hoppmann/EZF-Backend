pub mod MsSql;
pub mod MySql;
pub mod Odbc;

pub(crate) const USERNAME: &'static str = "USERNAME";
pub(crate) const PASSWORD: &'static str = "PASSWORD";
pub(crate) const DBSERVER: &'static str = "DBSERVER";
pub(crate) const DATABASENAME: &'static str = "DATABASENAME";

#[cfg(feature = "db_mssql")]
pub mod MsSqlWorker {
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use welds::state::DbState;
    use welds::{Client, Row, WeldsError};
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;

    pub fn getConfig(path: &str, json: &str) -> Result<Config, String> {
        super::MsSql::MsSqlConfigFactory::create(path, json)
    }

    pub fn establishConnector(
        config: &Config,
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        super::MsSql::MsSqlConnectionFactory::establishConnector(config)
    }

    pub fn removeConnector() -> anyhow::Result<(), String> {
        super::MsSql::MsSqlConnectionFactory::removeConnector()
    }

    pub fn fetchData<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        super::MsSql::MsSqlConnectionFactory::fetchData::<T>(sql, params, connector)
    }

    pub async fn fetchDataAsync<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        super::MsSql::MsSqlConnectionFactory::fetchDataAsync::<T>(sql, params, connector).await
    }

    pub fn execute(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient,
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        super::MsSql::MsSqlConnectionFactory::execute(sql, params, connector)
    }

    pub async fn executeAsync(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client,
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        super::MsSql::MsSqlConnectionFactory::executeAsync(sql, params, connector).await
    }

    pub fn isConnected() -> bool {
        super::MsSql::MsSqlConnectionFactory::isConnected()
    }
}

#[cfg(feature = "db_mysql")]
pub mod MySqlWorker {
    use crate::Database::MySql::{Config::MySqlConfig::Config, Engine::MySqlQueryFactory};
    use sqlx::FromRow;
    use welds_connections::mysql::MysqlClient;

    pub fn BuildSqlExpression(
        resourceOption: Option<&String>,
        params: Vec<&str>,
    ) -> anyhow::Result<String, ()> {
        MySqlQueryFactory::BuildSqlExpression(resourceOption, params)
    }

    pub fn getConfig(path: &str, json: &str) -> Result<Config, String> {
        super::MySql::MySqlConfigFactory::create(path, json)
    }

    pub fn establishConnector(
        config: &Config,
    ) -> anyhow::Result<MysqlClient, welds_connections::Error> {
        super::MySql::MySqlConnectionFactory::establishConnector(config)
    }

    pub fn removeConnector() -> anyhow::Result<(), String> {
        super::MySql::MySqlConnectionFactory::removeConnector()
    }

    pub fn fetchData<T>(
        resourceOption: Option<&String>,
        sqlWhereclauseOption: Option<&String>,
        sqlLimitOption: Option<&String>,
        connector: &mut MysqlClient,
    ) -> anyhow::Result<Vec<T>, welds_connections::Error>
    where
        T: for<'r> FromRow<'r, sqlx::mysql::MySqlRow> + Unpin + Send + Sync,
    {
        super::MySql::MySqlConnectionFactory::fetchData(
            resourceOption,
            sqlWhereclauseOption,
            sqlLimitOption,
            connector,
        )
    }

    pub fn isConnected() -> bool {
        super::MySql::MySqlConnectionFactory::isConnected()
    }
}

#[cfg(feature = "db_odbc")]
pub mod ODBClWorker {
    use std::error::Error;

    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use crate::Database::Odbc::{self, OdbcSupportedType};
    use odbc::safe::{AutocommitMode, AutocommitOn};
    use odbc::{Connection, DiagnosticRecord, Environment, OdbcType, Version3};

    pub fn getConfig(path: &str, json: &str) -> Result<Config, String> {
        super::MsSql::MsSqlConfigFactory::create(path, json)
    }

    pub fn establishConnector<'env>(
        enviro: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
        Odbc::OdbcConnectionFactory::establishConnector(enviro, config)
    }

    pub fn fetchData<T, AC>(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &Connection<'_, AC>,
    ) -> anyhow::Result<Vec<T>, Box<dyn Error>>
    where
        T: OdbcSupportedType,
        AC: AutocommitMode,
    {
        Odbc::OdbcConnectionFactory::fetchData::<T, AC>(sql, params, connector)
    }

    pub fn isConnected() -> bool {
        Odbc::OdbcConnectionFactory::isConnected()
    }
}

pub fn testConnection(path: &str, json: &str) -> bool {
    let mut result = true;

    #[cfg(feature = "db_odbc")]
    {
        let ref config = MsSql::Config::MsSqlConfig::Config::builder()
            .read_config(json)
            .unwrap()
            .build(Some(&path));
        let env = odbc::create_environment_v3().map_err(|e| e.unwrap());
        if let Ok(e) = env {
            // Establish a connection to the database using the ODBC configuration.

            let res = ODBClWorker::establishConnector(&e, config);
            result = result && res.is_ok();
        }
    }
    #[cfg(feature = "db_mssql")]
    {
        let ref config = MsSql::Config::MsSqlConfig::Config::builder()
            .read_config(json)
            .unwrap()
            .build(Some(&path));

        let res = MsSqlWorker::establishConnector(config);
        result = result && res.is_ok();
    }
    #[cfg(feature = "db_mysql")]
    {
        let ref config = MySql::Config::MySqlConfig::Config::builder()
            .read_config(json)
            .unwrap()
            .build(Some(&path));

        let res = MySqlWorker::establishConnector(config);
        result = result && res.is_ok();
    }

    result
}
