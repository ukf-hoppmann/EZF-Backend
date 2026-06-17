//! # Database Module
//!
//! This module provides abstractions and utilities for interacting with various database backends,
//! including MsSql, MySql, and ODBC. It defines common constants, enums, data structures, and
//! builder patterns to facilitate database operations such as filtering, sorting, and query construction.
//!
//! ## Modules
//! - `Filter`: Filtering utilities and types.
//! - `MsSql`: Microsoft SQL Server specific implementations.
//! - `MySql`: MySQL specific implementations.
//! - `Odbc`: ODBC generic database support.
//! - `Transactions`: Transaction management utilities.
//!
//! ## Constants
//! - `USERNAME`, `PASSWORD`, `DBSERVER`, `DATABASENAME`: Common database connection keys.
//! - `TEXT_VALUE`, `BOOL_VALUE`, `NUMBER_VALUE`, `ENUM_VALUE`, `DATETIME_VALUE`, `FORMFORM_VALUE`: Value type keys for serialization and query building.
//!
//! ## Enums
//! - `FilterTableKey`: Represents the type of filterable table columns.
//! - `UriQueryKey`: Keys used in URI query parameters.
//! - `PivotColumnType`: Types of pivot columns.
//! - `SortRule`: Sorting rules (ascending, descending, unknown).
//! - `LogicalConjunctionKey`: Logical conjunctions for filter expressions (AND, OR, unknown).
//! - `FilterFunctionKey`: Supported filter functions (e.g., CONTAINS, EQUALS, etc.).
//! - `ValueType`: Represents the type of value in a filter or query.
//!
//! ## Structs
//! - `FilterStruct`: Represents a filter with a column label, logic, and conditions.
//! - `Condition`: Represents a single filter condition.
//! - `SqlBuilder`: Utility for building SQL queries with parameter substitution.
//!
//! ## MsSqlWorker (feature = "db_mssql")
//! Provides MsSql-specific query building, connection management, and data fetching utilities.
//! - `ColumnSort`: Represents sorting information for a column.
//! - `ColumnFilter`: Represents filtering information for a column.
//! - Functions for configuration, connection, data fetching (sync/async), and query execution.
//!
//! ## MySqlWorker (feature = "db_mysql")
//! Provides MySql-specific query building, connection management, and data fetching utilities.
//!
//! ## ODBClWorker (feature = "db_odbc")
//! Provides ODBC-specific connection management and data fetching utilities.
//!
//! ## Utility Functions
//! - `testConnection`: Tests the database connection for the enabled backend(s).
//!
//! ## Features
//! - `db_mssql`: Enables MsSql support.
//! - `db_mysql`: Enables MySql support.
//! - `db_odbc`: Enables ODBC support.
//!
//! ## Dependencies
//! - `serde`: For serialization and deserialization.
//! - `welds_connections`: For database connection abstractions.
//! - `sqlx`: For MySql row mapping (when enabled).
//! - `odbc`: For ODBC support (when enabled).
//!
//! ## Usage
//! Import the desired worker module based on the enabled feature and use the provided functions to
//! establish connections, build queries, and fetch data from the database.
pub mod Filter;
pub mod MsSql;
pub mod MySql;
pub mod Odbc;
pub mod TransactionMacros;

use chrono::{ NaiveDateTime, Timelike };
use serde::{ Deserialize, Serialize };
use welds::WeldsError;
use welds_connections::{ Param };

pub(crate) const USERNAME: &'static str = "USERNAME";
pub(crate) const PASSWORD: &'static str = "PASSWORD";
pub(crate) const DBSERVER: &'static str = "DBSERVER";
pub(crate) const DATABASENAME: &'static str = "DATABASENAME";

pub(crate) const TEXT_VALUE: &'static str = "textValue";
pub(crate) const BOOL_VALUE: &'static str = "boolValue";
pub(crate) const NUMBER_VALUE: &'static str = "numberValue";
pub(crate) const ENUM_VALUE: &'static str = "enumValue";
pub(crate) const DATETIME_VALUE: &'static str = "dateValue";
pub(crate) const FORMFORM_VALUE: &'static str = "formFormValue";

pub const DATABASE_TIMESTAMP_FORMAT: &'static str = "%Y-%m-%d %H:%M:%S%.3f";

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum FilterTableKey {
        STR = 0x1,
        DATE = 0x2,
        INTEGER = 0x3,
        FLOAT = 0x4,
        BOOL = 0x5,
        ENUM = 0x6,
        FORM = 0x7,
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
        ProcessValueId = 0x5,
    }
}

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum PivotColumnType {
        Unknown = 0x0,
        NAME = 0x1,
        ID = 0x2,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum SortRule {
        #[default]
        Unknown = 0x0,
        ASC = 0x1,
        DESC = 0x2,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum LogicalConjunctionKey {
        #[default]
        Unknown = 0x0,
        AND = 0x1,
        OR = 0x2,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum FilterFunctionKey {
        #[default]
        Unknown = 0x0,
        CONTAINS = 0x1,
        NOTCONTAINS = 0x2,
        EQUALS = 0x3,
        NOTEQUAL = 0x4,
        STARTSWITH = 0x5,
        ENDSWITH = 0x6,
        LESSTHAN = 0x7,
        LESSTHANOREQUAL = 0x8,
        GREATERTHAN = 0x9,
        GREATERTHANOREQUAL = 0x10,
        BLANK = 0x11,
        NOTBLANK = 0x12,
    }
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub(crate) enum ValueType {
    Text,
    Bool,
    Number,
    Enum,
    DateTime,
    Form,
    Static(String),
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FilterStruct {
    pub column_label: String,
    pub logic: Option<String>,
    pub conditions: Vec<Condition>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Condition {
    pub json_key: String,
    pub operator: String,
    pub value: Option<String>,
}

impl ValueType {
    fn as_str(&self) -> &str {
        match self {
            ValueType::Text => TEXT_VALUE,
            ValueType::Bool => BOOL_VALUE,
            ValueType::Number => NUMBER_VALUE,
            ValueType::Enum => ENUM_VALUE,
            ValueType::DateTime => DATETIME_VALUE,
            ValueType::Form => FORMFORM_VALUE,
            ValueType::Static(v) => v,
        }
    }
}

pub(crate) struct SqlBuilder {
    pub sql: String,
    pub params: Vec<Box<dyn Param + Sync>>,
}

impl SqlBuilder {
    pub(crate) fn new(base: &str) -> Self {
        Self { sql: base.to_string(), params: Vec::new() }
    }

    pub(crate) fn push_param(&mut self, value: Box<dyn Param + Sync>) -> String {
        self.params.push(value);
        format!("@p{}", self.params.len())
    }

    pub(crate) fn replace(&mut self, key: &str, value: &str) {
        let token = format!("{{{}}}", key);
        self.sql = self.sql.replace(&token, value);
    }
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

#[cfg(feature = "db_mssql")]
pub mod MsSqlWorker {
    use crate::Database::Filter::FilterQuery::FilterRoot;
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use crate::Database::MsSql::SequentiallyData;
    use crate::Database::{ FilterFunctionKey, LogicalConjunctionKey, SortRule };
    use crate::Helper::Functions::to_static_str;
    use welds::state::DbState;
    use welds::{ Client, Row, WeldsError };
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;
    use welds_connections::row::MssqlRowWrapper;

    #[derive(Default)]
    pub struct ColumnSort {
        pub type_field: String,
        pub columnName: String, // Column name with rule of sorting
        pub rule: SortRule, // rule: ascent, descent
    }

    impl ColumnSort {
        pub fn build(type_field: &str, rules: &str) -> Option<Self> {
            let columnName = rules
                .split('+')
                .nth(0)
                .map(|s| s.to_string())
                .unwrap_or_default();
            if !columnName.is_empty() {
                let mut this = ColumnSort::default();
                this.type_field = type_field.to_lowercase();
                this.columnName = columnName;
                let rule = rules
                    .split('+')
                    .nth(1)
                    .map(|s| s.to_string())
                    .unwrap_or_default();

                if rule.contains(&SortRule::DESC.to_string().to_lowercase()) {
                    this.rule = SortRule::DESC;
                } else if rule.contains(&SortRule::ASC.to_string().to_lowercase()) {
                    this.rule = SortRule::ASC;
                }

                return Some(this);
            }

            None
        }
    }

    #[derive(Default)]
    pub struct ColumnFilter {
        pub index: usize,
        pub table: String,
        pub type_field: String,
        pub rule: Vec<((String, Option<FilterFunctionKey>), Option<LogicalConjunctionKey>)>, // filter regex and releated filtering function
    }

    impl ColumnFilter {
        pub fn build(
            index: usize,
            table: &str,
            type_field: &str,
            rules: &'static str
        ) -> Option<Self> {
            let mut this = ColumnFilter::default();
            let mut rule = Vec::new();

            this.index = index;
            this.table = table.to_lowercase();
            this.type_field = type_field.to_uppercase();
            let mut logicalKey = LogicalConjunctionKey::Unknown;
            if rules.contains(&LogicalConjunctionKey::AND.to_string().to_uppercase()) {
                logicalKey = LogicalConjunctionKey::AND;
            } else if rules.contains(&LogicalConjunctionKey::OR.to_string().to_uppercase()) {
                logicalKey = LogicalConjunctionKey::OR;
            }

            let locicalKeyStr = logicalKey.to_string().to_uppercase();

            let cnt = rules.split(&format!("+{}+", locicalKeyStr)).count();

            for i in 0..cnt {
                let leftRuleSearchString = rules
                    .split(&format!("+{}+", locicalKeyStr))
                    .nth(i)
                    .map(|s| s.to_string())
                    .as_ref()
                    .and_then(|s| s.split('+').nth(1))
                    .map(|s| s.to_string())
                    .unwrap_or_default();

                let leftRuleSearchFunction = rules
                    .split(&format!("+{}+", locicalKeyStr))
                    .nth(i)
                    .map(|s| s.to_string())
                    .as_ref()
                    .and_then(|s| s.split('+').nth(0))
                    .map(|s| s.to_string().to_uppercase())
                    .unwrap_or_default();

                let mut functionKey = None;
                let functionKeyResult = leftRuleSearchFunction.parse::<FilterFunctionKey>();
                if let Ok(function) = functionKeyResult {
                    functionKey = Some(function);
                }

                if 0 == i {
                    rule.push(((leftRuleSearchString, functionKey), None));
                } else {
                    rule.push(((leftRuleSearchString, functionKey), Some(logicalKey)));
                }
            }

            if !rule.is_empty() {
                this.rule = rule;
                return Some(this);
            }

            None
        }
    }

    pub fn getConfig(path: &str, json: &str) -> Result<Config, String> {
        super::MsSql::MsSqlConfigFactory::create(path, json)
    }

    pub fn establishConnector(
        config: &Config
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        super::MsSql::MsSqlConnectionFactory::establishConnector(config)
    }

    pub fn removeConnector() -> anyhow::Result<(), String> {
        super::MsSql::MsSqlConnectionFactory::removeConnector()
    }

    pub fn fetchData<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        super::MsSql::MsSqlConnectionFactory::fetchData::<T>(sql, params, connector)
    }

    pub async fn fetchDataAsync<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        super::MsSql::MsSqlConnectionFactory::fetchDataAsync::<T>(sql, params, connector).await
    }

    pub fn fetchDataSequentially<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper>,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        super::MsSql::MsSqlConnectionFactory::fetchDataSequentially::<T>(sql, params, connector)
    }

    pub async fn fetchDataSequentiallyAsync<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper>,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        super::MsSql::MsSqlConnectionFactory::fetchDataSequentiallyAsync::<T>(
            sql,
            params,
            connector
        ).await
    }

    pub fn execute(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        super::MsSql::MsSqlConnectionFactory::execute(sql, params, connector)
    }

    pub async fn executeAsync(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        super::MsSql::MsSqlConnectionFactory::executeAsync(sql, params, connector).await
    }

    pub fn isConnected() -> bool {
        super::MsSql::MsSqlConnectionFactory::isConnected()
    }

    pub fn getSortQueryValueByKey(type_field: &str, sortQuery: &str) -> Option<ColumnSort> {
        ColumnSort::build(type_field, sortQuery)
    }

    pub fn getFilterruleQueryValueByColumn(
        filterRoot: &FilterRoot,
        filterConjunctions: &mut Option<Vec<String>>
    ) -> Option<Vec<(String, ColumnFilter)>> {
        if let Some(filtering) = filterRoot.tablefilterquery.properties.filtering.as_ref() {
            let ref filteringColumns = filtering.columns;
            if !filteringColumns.is_empty() {
                let mut rules: Vec<(String, ColumnFilter)> = Vec::default();
                for column in filteringColumns.iter().enumerate() {
                    if
                        let Some(columnFilter) = ColumnFilter::build(
                            column.0,
                            &column.1.table,
                            &column.1.type_field,
                            to_static_str(column.1.expression.clone())
                        )
                    {
                        rules.push((column.1.pivot.clone(), columnFilter));
                    }
                }

                *filterConjunctions = filterRoot.tablefilterquery.properties.filtering
                    .as_ref()
                    .and_then(|f| {
                        if
                            f.conjunctions.is_some() &&
                            !f.conjunctions.as_ref().unwrap().is_empty()
                        {
                            Some(f.conjunctions.as_ref().unwrap().clone())
                        } else {
                            None
                        }
                    });

                return Some(rules);
            }
        }

        None
    }

    pub async fn ReadAllTableDataForUserGroup<T>(
        expression: &str,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let userResult = fetchDataAsync::<T>(&expression, &[], connector).await?;
        Ok(userResult)
    }

    pub async fn executeTableFilterQuery<T>(
        sqlQuery: &mut String,
        runFilters: bool,
        filterQuery: Option<&FilterRoot>,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let ref filterExpression =
            crate::Database::MsSql::Engine::ms_sql_query_factory::build_query(
                sqlQuery,
                runFilters,
                filterQuery
            )?;

        crate::Logging::Logger::Log::Dump(
            "Generated filter sql script for deserialized results in process view: {}",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&filterExpression.sql]
        );

        fetchDataAsync::<T>(&filterExpression.sql, &[], connector).await
    }

    pub async fn executeTableFilterRawQuery<T>(
        sqlQuery: &mut String,
        runFilters: bool,
        filterQuery: Option<&FilterRoot>,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let ref filterExpression =
            crate::Database::MsSql::Engine::ms_sql_query_factory::build_query(
                sqlQuery,
                runFilters,
                filterQuery
            )?;

        crate::Logging::Logger::Log::Dump(
            "Generated filter sql script for raw results in process view: {}",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&filterExpression.sql]
        );

        fetchDataSequentiallyAsync::<T>(&filterExpression.sql, &[], connector).await
    }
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

pub fn testConnection(path: &str, json: &str) -> bool {
    let mut result = true;

    #[cfg(feature = "db_odbc")]
    {
        let ref config = MsSql::Config::MsSqlConfig::Config
            ::builder()
            .read_config(json)
            .unwrap()
            .build(Some(&path));
        let env = odbc::create_environment_v3().map_err(|e| e.unwrap());
        if let Ok(e) = env {
            // Establish a connection to the database using the ODBC configuration.

            let res = ODBClWorker::establishConnectorAutocommitOn(&e, config);
            result = result && res.is_ok();
        }
    }
    #[cfg(feature = "db_mssql")]
    {
        let ref config = MsSql::Config::MsSqlConfig::Config
            ::builder()
            .read_config(json)
            .unwrap()
            .build(Some(&path));

        let res = MsSqlWorker::establishConnector(config);
        result = result && res.is_ok();
    }
    #[cfg(feature = "db_mysql")]
    {
        let ref config = MySql::Config::MySqlConfig::Config
            ::builder()
            .read_config(json)
            .unwrap()
            .build(Some(&path));

        let res = MySqlWorker::establishConnector(config);
        result = result && res.is_ok();
    }

    result
}
