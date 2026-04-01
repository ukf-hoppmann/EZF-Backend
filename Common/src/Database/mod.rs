//! # Database Module
//!
//! This module provides abstractions and utilities for interacting with different database backends,
//! including MsSql, MySql, and ODBC. It defines common constants, enums for filtering and sorting,
//! and worker modules for each supported database type. The module is designed to be feature-gated
//! so that only the required database backends are compiled and included.
//!
//! ## Modules
//! - `Filter`: Filtering utilities and types.
//! - `MsSql`: MsSql-specific configuration and connection logic.
//! - `MySql`: MySql-specific configuration and connection logic.
//! - `Odbc`: ODBC-specific configuration and connection logic.
//!
//! ## Constants
//! - `USERNAME`, `PASSWORD`, `DBSERVER`, `DATABASENAME`: Common database connection keys.
//!
//! ## Enums
//! - `FilterTableKey`: Represents the type of filterable table columns.
//! - `UriQueryKey`: Represents keys used in URI queries for filtering and data selection.
//! - `PivotColumnType`: Represents types of pivot columns.
//! - `SortRule`: Represents sorting rules (ascending, descending, unknown).
//! - `LogicalConjunctionKey`: Represents logical conjunctions (AND, OR, unknown).
//! - `FilterFunctionKey`: Represents filtering functions (e.g., CONTAINS, EQUALS, etc.).
//!
//! ## Worker Modules
//!
//! ### MsSqlWorker (feature = "db_mssql")
//! Provides MsSql-specific connection management, query execution, and filter/sort utilities.
//! - `ColumnSort`, `ColumnFilter`: Helper structs for sorting and filtering columns.
//! - Functions for establishing/removing connectors, executing queries, and building filter/sort expressions.
//!
//! ### MySqlWorker (feature = "db_mysql")
//! Provides MySql-specific connection management and query execution utilities.
//! - Functions for establishing/removing connectors, executing queries, and building SQL expressions.
//!
//! ### ODBClWorker (feature = "db_odbc")
//! Provides ODBC-specific connection management and query execution utilities.
//! - Functions for establishing connectors (autocommit on/off), executing queries, and checking connection status.
//!
//! ## Utility Functions
//! - `testConnection`: Attempts to establish a connection to the configured database backend(s) and returns `true` if successful.
//!
//! ## Feature Flags
//! - `db_mssql`: Enables MsSql support.
//! - `db_mysql`: Enables MySql support.
//! - `db_odbc`: Enables ODBC support.
//!
//! ## Usage
//! Enable the desired database backend via Cargo features and use the corresponding worker module to manage connections and execute queries.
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

#[cfg(feature = "db_mssql")]
pub mod MsSqlWorker {
    use crate::Database::Filter::FilterQuery::FilterRoot;
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use crate::Database::{ FilterFunctionKey, LogicalConjunctionKey, SortRule };
    use crate::Helper::Functions::to_static_str;
    use welds::state::DbState;
    use welds::{ Client, Row, WeldsError };
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;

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
            crate::Database::MsSql::Engine::MsSqlQueryFactory::buildSqlTableFilterQuery(
                sqlQuery,
                runFilters,
                filterQuery
            )?;

        crate::Logging::Logger::Log::Dump(
            "Generated filter sql script for process view: {}",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&filterExpression]
        );

        fetchDataAsync::<T>(filterExpression, &[], connector).await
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
