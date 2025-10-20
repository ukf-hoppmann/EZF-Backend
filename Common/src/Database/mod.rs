//! Database module providing abstractions and utilities for working with different database backends.
//!
//! # Modules
//! - `Filter`: Filtering utilities and types.
//! - `MsSql`: Microsoft SQL Server specific implementations.
//! - `MySql`: MySQL specific implementations.
//! - `Odbc`: ODBC generic database support.
//!
//! # Constants
//! - `USERNAME`, `PASSWORD`, `DBSERVER`, `DATABASENAME`: Common connection string keys.
//!
//! # Enums
//! - `UriQueryKey`: Keys for URI query parameters.
//! - `SortRule`: Sorting order (ASC, DESC, Unknown).
//! - `LogicalConjunctionKey`: Logical conjunctions (AND, OR, Unknown).
//! - `FilterFunctionKey`: Filtering functions (CONTAINS, EQUALS, etc.).
//!
//! # Workers
//!
//! ## MsSqlWorker (enabled with `db_mssql` feature)
//! Provides methods for configuration, connection management, data fetching, and query building for Microsoft SQL Server.
//! - `ColumnSort`: Represents a column and its sort rule.
//! - `ColumnFilter`: Represents filter rules for a column.
//! - `getConfig`, `establishConnector`, `removeConnector`: Manage configuration and connections.
//! - `fetchData`, `fetchDataAsync`: Fetch data synchronously or asynchronously.
//! - `execute`, `executeAsync`: Execute SQL statements.
//! - `isConnected`: Check connection status.
//! - `getSortQueryValueByKey`, `getFilterruleQueryValueByColumn`: Parse sort and filter queries.
//! - `ReadAllTableDataForUserGroup`, `executeTableFilterQuery`: High-level data access functions.
//!
//! ## MySqlWorker (enabled with `db_mysql` feature)
//! Provides methods for configuration, connection management, and data fetching for MySQL.
//! - `BuildSqlExpression`: Build SQL expressions.
//! - `getConfig`, `establishConnector`, `removeConnector`: Manage configuration and connections.
//! - `fetchData`: Fetch data.
//! - `isConnected`: Check connection status.
//!
//! ## ODBClWorker (enabled with `db_odbc` feature)
//! Provides methods for configuration, connection management, and data fetching for ODBC-compatible databases.
//! - `getConfig`, `establishConnectorAutocommitOn`, `establishConnectorAutocommitOff`: Manage configuration and connections.
//! - `fetchData`, `Execute`: Fetch data and execute statements.
//! - `isConnected`: Check connection status.
//!
//! # Utility Functions
//! - `testConnection`: Test database connectivity for the enabled backend.
//!
//! # Features
//! - `db_mssql`: Enable Microsoft SQL Server support.
//! - `db_mysql`: Enable MySQL support.
//! - `db_odbc`: Enable ODBC support.
//!
//! # Dependencies
//! - `welds`, `welds_connections`: Database abstraction and connection management.
//! - `sqlx`: Used for MySQL row mapping.
//! - `odbc`: Used for ODBC connections.
//!
//! # Usage
//! Enable the desired database backend feature and use the corresponding worker module for database operations.
pub mod Filter;
pub mod MsSql;
pub mod MySql;
pub mod Odbc;

pub(crate) const USERNAME: &'static str = "USERNAME";
pub(crate) const PASSWORD: &'static str = "PASSWORD";
pub(crate) const DBSERVER: &'static str = "DBSERVER";
pub(crate) const DATABASENAME: &'static str = "DATABASENAME";

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum FilterTableKey {
        STR = 0x1,
        DATE = 0x2,
        FLOAT = 0x3,
        BOOL = 0x4,
        ENUM = 0x5
    }
}

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriQueryKey {
        PId = 0x1,
        FId = 0x2,
        Table = 0x3,
        Filter = 0x4,
        Template = 0x5
    }
}

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum PivotColumnType {
        Unknown = 0x0,
        Name = 0x1,
        Id = 0x2,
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
    pub enum SortAction {
        #[default]
        Inline = 0x1,
        Post = 0x2,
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
        BEFORE = 0x7,
        AFTER = 0x8,
        BLANK = 0x9,
        NOTBLANK = 0x10,
    }
}

#[cfg(feature = "db_mssql")]
pub mod MsSqlWorker {
    use crate::Database::Filter::FilterQuery::FilterRoot;
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use crate::Database::MsSql::Engine::MsSqlQueryFactory::buildSqlTableFilterQuery;
    use crate::Database::{FilterFunctionKey, LogicalConjunctionKey, SortAction, SortRule};
    use crate::Helper::Functions::to_static_str;
    use welds::state::DbState;
    use welds::{Client, Row, WeldsError};
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;

    #[derive(Default)]
    pub struct ColumnSort {
        pub action: SortAction,
        pub columnName: String, // Column name with rule of sorting
        pub rule: SortRule,     // rule: ascent, descent
    }

    impl ColumnSort {
        pub fn build(action: SortAction, rules: &str) -> Option<Self> {
            let columnName = rules
                .split('+')
                .nth(0)
                .map(|s| s.to_string())
                .unwrap_or_default();
            if !columnName.is_empty() {
                let mut this = ColumnSort::default();
                this.action = action;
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
        pub rule: Vec<(
            (String, Option<FilterFunctionKey>),
            Option<LogicalConjunctionKey>,
        )>, // filter regex and releated filtering function
    }

    impl ColumnFilter {
        pub fn build(
            index: usize,
            table: &str,
            type_field: &str,
            rules: &'static str,
        ) -> Option<Self> {
            let mut this = ColumnFilter::default();
            let mut rule = Vec::new();

            this.index = index;
            this.table = table.to_lowercase();
            this.type_field = type_field.to_lowercase();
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
        connector: &mut MssqlClient,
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

    pub fn getSortQueryValueByKey(action: SortAction, sortQuery: &str) -> Option<ColumnSort> {
        ColumnSort::build(action, sortQuery)
    }

    pub fn getFilterruleQueryValueByColumn(
        filterRoot: &FilterRoot,
        filterConjunctions: &mut Option<Vec<String>>,
    ) -> Option<Vec<(String, ColumnFilter)>> {
        if !filterRoot
            .tablefilterquery
            .properties
            .pivotcolumns
            .is_empty()
        {
            let mut rules: Vec<(String, ColumnFilter)> = Vec::default();
            for column in filterRoot.tablefilterquery.properties.pivotcolumns.iter() {
                let found = filterRoot
                    .tablefilterquery
                    .properties
                    .filtering
                    .as_ref()
                    .unwrap()
                    .columns
                    .iter()
                    .enumerate()
                    .find(|r| r.1.pivot.eq(&column.value));
                if let Some(filtercolumn) = found {
                    if let Some(columnFilter) = ColumnFilter::build(
                        filtercolumn.0,
                        &column.table,
                        &column.type_field,
                        to_static_str(filtercolumn.1.expression.clone()),
                    ) {
                        rules.push((column.value.clone(), columnFilter));
                    }
                }
            }

            *filterConjunctions = filterRoot
                .tablefilterquery
                .properties
                .filtering
                .as_ref()
                .and_then(|f| {
                    if f.conjunctions.is_some() && !f.conjunctions.as_ref().unwrap().is_empty() {
                        Some(f.conjunctions.as_ref().unwrap().clone())
                    } else {
                        None
                    }
                });

            return Some(rules);
        }

        None
    }

    pub async fn ReadAllTableDataForUserGroup<T>(
        expression: &str,
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let userResult = fetchDataAsync::<T>(&expression, &[], connector).await?;
        Ok(userResult)
    }

    pub async fn executeTableFilterQuery<T>(
        expressionEnvelope: Option<&String>,
        sqlSelectionHeader: &str,
        sqlExtension: &str,
        filterQuery: Option<&FilterRoot>,
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let ref filterExpression = buildSqlTableFilterQuery(
            expressionEnvelope,
            sqlSelectionHeader,
            sqlExtension,
            filterQuery,
        )?;

        crate::Logging::Logger::Log::Dump(
            "Generated sql script: {}",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&filterExpression],
        );

        fetchDataAsync::<T>(filterExpression, &[], connector).await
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
    use odbc::safe::{AutocommitMode, AutocommitOff, AutocommitOn};
    use odbc::{Connection, DiagnosticRecord, Environment, OdbcType, Version3};
    use welds_connections::ExecuteResult;

    pub fn getConfig(path: &str, json: &str) -> Result<Config, String> {
        super::MsSql::MsSqlConfigFactory::create(path, json)
    }

    pub fn establishConnectorAutocommitOn<'env>(
        enviro: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOn>, DiagnosticRecord> {
        Odbc::OdbcConnectionFactory::establishConnectorAutoCommitOn(enviro, config)
    }

    pub fn establishConnectorAutocommitOff<'env>(
        enviro: &'env Environment<Version3>,
        config: &Config,
    ) -> anyhow::Result<Connection<'env, AutocommitOff>, DiagnosticRecord> {
        Odbc::OdbcConnectionFactory::establishConnectorAutoCommitOff(enviro, config)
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

    pub fn Execute<AC>(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &mut Connection<'_, AutocommitOff>,
    ) -> anyhow::Result<ExecuteResult, Box<dyn Error>>
    where
        AC: AutocommitMode,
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
        let ref config = MsSql::Config::MsSqlConfig::Config::builder()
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
