/// Database module for managing connections, queries, and operations across multiple database systems.
///
/// This module provides a comprehensive abstraction layer for database operations supporting
/// MS SQL Server, MySQL, and ODBC connections. It includes:
///
/// # Submodules
/// - `Filter`: Legacy compatibility re-export for the database-independent filter contract
/// - `MsSql`: MS SQL Server specific implementations
/// - `MySql`: MySQL specific implementations
/// - `Odbc`: ODBC connection support
///
/// # Database Configuration
/// Supports configuration via constants for connection parameters:
/// - `USERNAME`, `PASSWORD`, `DBSERVER`, `DATABASENAME`
///
/// # Value Types
/// Serialization constants for various data types:
/// - `TEXT_VALUE`, `BOOL_VALUE`, `NUMBER_VALUE`, `ENUM_VALUE`, `DATETIME_VALUE`, `FORMFORM_VALUE`
///
/// # Timestamp Formats
/// - `DATABASE_TIMESTAMP_FORMAT`: "%Y-%m-%d %H:%M:%S.%f"
/// - `DATABASE_TIMESTAMP_ISO_FORMAT`: "%Y-%m-%dT%H:%M:%S.%f"
///
/// # Enums
/// - `DatabaseAuth`: Authentication methods (AUTO, SERVERAUTH, NTLM)
/// - `FilterTableKey`: Data type keys for filtering
/// - `UriQueryKey`: URI query parameter keys
/// - `UriExtensionQueryKey`: Extended URI query parameter keys
/// - `PivotColumnType`: Pivot column types
/// - `SortRule`: Sorting directions (ASC, DESC)
/// - `LogicalConjunctionKey`: Logical operators (AND, OR)
/// - `FilterFunctionKey`: Filter operations (CONTAINS, EQUALS, etc.)
/// - `ValueType`: Internal value type representation
///
/// # Structs
/// - `FilterStruct`: Structure for filter definitions with conditions
/// - `Condition`: Individual filter condition
/// - `SqlBuilder`: SQL query builder with parameterized query support
///
/// # Feature Gated Modules
/// - `MsSql` (feature: "db_mssql"): MSSQL connection, query, and execution infrastructure
/// - `MySqlWorker` (feature: "db_mysql"): MySQL operations
/// - `ODBClWorker` (feature: "db_odbc"): ODBC operations
///
/// # Connection Management
/// Database-specific connection and execution infrastructure is exposed through the
/// corresponding database module; the old MSSQL worker facade is intentionally removed.
pub mod MsSql;
pub mod MySql;
pub mod Odbc;

use chrono::{ NaiveDateTime, Timelike };
use rust_embed::RustEmbed;
use welds::{ Client, WeldsError };
use welds_connections::{ Param };

pub(crate) const USERNAME: &'static str = "USERNAME";
pub(crate) const PASSWORD: &'static str = "PASSWORD";
pub(crate) const DBSERVER: &'static str = "DBSERVER";
pub(crate) const DATABASENAME: &'static str = "DATABASENAME";

pub const DATABASE_TIMESTAMP_FORMAT: &'static str = "%Y-%m-%d %H:%M:%S.%f";
pub const DATABASE_TIMESTAMP_ISO_FORMAT: &'static str = "%Y-%m-%dT%H:%M:%S.%f";

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum DatabaseAuth {
        AUTO = 0x0,
        SERVERAUTH = 0x1,
        NTLM = 0x2,
    }
}

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriQueryKey {
        PId = 0x1,
        FId = 0x2,
        Table = 0x3,
        Filter = 0x4,
        Template = 0x5,
        PFvId = 0x6,
        CFvId = 0x7,
        IncludeInactives = 0x10,
    }
}

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriExtensionQueryKey {
        FormId = 0x1,
        FieldId = 0x2,
        OptionNames = 0x3,
        Value = 0x4,
        FormValueId = 0x5,
    }
}

pub struct SqlBuilder {
    pub sql: String,
    pub params: Vec<Box<dyn Param + Sync>>,
}

impl SqlBuilder {
    pub fn new(base: &str) -> Self {
        Self { sql: base.to_string(), params: Vec::new() }
    }

    pub fn push_param(&mut self, value: Box<dyn Param + Sync>) -> String {
        self.params.push(value);
        format!("@p{}", self.params.len())
    }

    pub fn replace(&mut self, key: &str, value: &str) {
        let token = format!("{{{}}}", key);
        self.sql = self.sql.replace(&token, value);
    }
}

pub(crate) async fn check_connection<C>(client: &C) -> Result<(), welds_connections::Error>
    where C: Client + ?Sized
{
    client.execute("SELECT 1;", &[]).await.map(|_| ())
}

pub fn read_sql_asset<T: RustEmbed>(path: &str) -> Option<String> {
    T::get(path).and_then(|resource| { String::from_utf8(resource.data.into_owned()).ok() })
}

pub async fn is_connection_healthy<C>(client: &C) -> bool where C: Client + ?Sized {
    check_connection(client).await.is_ok()
}

pub fn current_utc_naive() -> Result<NaiveDateTime, WeldsError> {
    let utc = chrono::Utc::now();
    let time = chrono::NaiveTime
        ::from_hms_milli_opt(utc.hour(), utc.minute(), utc.second(), utc.nanosecond() / 1_000_000)
        .ok_or_else(||
            WeldsError::InsertFailed("- failed to construct current UTC time".to_string())
        )?;

    Ok(chrono::NaiveDateTime::new(utc.date_naive(), time))
}

pub fn convert_db_timestamp_to_str(timestamp: &str) -> anyhow::Result<NaiveDateTime, WeldsError> {
    let naive_datetime = NaiveDateTime::parse_from_str(
        timestamp,
        super::Database::DATABASE_TIMESTAMP_FORMAT
    )
        .or_else(|_| {
            NaiveDateTime::parse_from_str(timestamp, super::Database::DATABASE_TIMESTAMP_ISO_FORMAT)
        })
        .map_err(|err| {
            WeldsError::MigrationError(
                format!("- failed to parse initial created_at for process: {:?}", err)
            )
        })?;

    Ok(naive_datetime)
}

#[cfg(feature = "db_mysql")]
pub mod MySqlWorker {
    use crate::Database::MySql::{ Config::MySqlConfig::Config, Engine::MySqlQueryFactory };
    use sqlx::FromRow;
    use welds_connections::mysql::MysqlClient;

    pub fn BuildSqlExpression(
        resourceOption: Option<&String>,
        params: Vec<&str>
    ) -> anyhow::Result<String, ()> {
        MySqlQueryFactory::BuildSqlExpression(resourceOption, params)
    }

    pub fn getConfig(path: &str, json: &str) -> Result<Config, String> {
        super::MySql::MySqlConfigFactory::create(path, json)
    }

    pub fn establishConnector(
        config: &Config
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
        connector: &mut MysqlClient
    ) -> anyhow::Result<Vec<T>, welds_connections::Error>
        where T: for<'r> FromRow<'r, sqlx::mysql::MySqlRow> + Unpin + Send + Sync
    {
        super::MySql::MySqlConnectionFactory::fetchData(
            resourceOption,
            sqlWhereclauseOption,
            sqlLimitOption,
            connector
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
    use crate::Database::Odbc::{ self, OdbcSupportedType };
    use odbc::safe::{ AutocommitMode, AutocommitOff, AutocommitOn };
    use odbc::{ Connection, DiagnosticRecord, Environment, OdbcType, Version3 };
    use welds_connections::ExecuteResult;

    pub fn getConfig(path: &str, json: &str) -> Result<Config, String> {
        super::MsSql::MsSqlConfigFactory::create(path, json)
    }

    pub fn establishConnectorAutocommitOn<'env>(
        enviro: &'env Environment<Version3>,
        config: &Config
    ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
        Odbc::OdbcConnectionFactory::establishConnectorAutoCommitOn(enviro, config)
    }

    pub fn establishConnectorAutocommitOff<'env>(
        enviro: &'env Environment<Version3>,
        config: &Config
    ) -> anyhow::Result<Connection<'env, AutocommitOff>, DiagnosticRecord> {
        Odbc::OdbcConnectionFactory::establishConnectorAutoCommitOff(enviro, config)
    }

    pub fn fetchData<T, AC>(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &Connection<'_, AC>
    )
        -> anyhow::Result<Vec<T>, Box<dyn Error>>
        where T: OdbcSupportedType, AC: AutocommitMode
    {
        Odbc::OdbcConnectionFactory::fetchData::<T, AC>(sql, params, connector)
    }

    pub fn Execute<AC>(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &mut Connection<'_, AutocommitOff>
    ) -> anyhow::Result<ExecuteResult, Box<dyn Error>>
        where AC: AutocommitMode
    {
        Odbc::OdbcConnectionFactory::execute(sql, params, connector)
    }

    pub fn isConnected() -> bool {
        Odbc::OdbcConnectionFactory::isConnected()
    }
}
