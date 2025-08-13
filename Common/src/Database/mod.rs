//! This module provides database abstraction and connection management for different database backends,
//! including Microsoft SQL Server (MsSql), MySQL, and ODBC-compatible databases. It exposes configuration
//! constants and worker modules for each supported backend, which are conditionally compiled based on
//! enabled features.
//!
//! # Modules
//! - `MsSql`: Contains MsSql-specific configuration and connection logic.
//! - `MySql`: Contains MySql-specific configuration and connection logic.
//! - `Odbc`: Contains ODBC-specific configuration and connection logic.
//!
//! # Constants
//! - `USERNAME`: Environment variable key for the database username.
//! - `PASSWORD`: Environment variable key for the database password.
//! - `DBSERVER`: Environment variable key for the database server address.
//! - `DATABASENAME`: Environment variable key for the database name.
//!
//! # Worker Modules
//! - `MsSqlWorker`: Provides functions for configuration, connection management, data fetching, and execution for MsSql databases.
//! - `MySqlWorker`: Provides functions for configuration, connection management, data fetching, and SQL expression building for MySql databases.
//! - `ODBClWorker`: Provides functions for configuration, connection management, and data fetching for ODBC-compatible databases.
//!
//! # Functions
//! - `testConnection`: Attempts to establish a connection to the configured database using the provided configuration path and JSON string. Returns `true` if the connection is successful, otherwise `false`.
//!
//! # Feature Flags
//! - `db_mssql`: Enables MsSql support and the `MsSqlWorker` module.
//! - `db_mysql`: Enables MySql support and the `MySqlWorker` module.
//! - `db_odbc`: Enables ODBC support and the `ODBClWorker` module.
//!
//! # Usage
//! Enable the desired database backend feature in your `Cargo.toml` to use the corresponding worker module.
//!
//! ```toml
//! [features]
//! db_mssql = []
//! db_mysql = []
//! db_odbc = []
//! ```
pub mod MsSql;
pub mod MySql;
pub mod Odbc;

pub(crate) const USERNAME: &'static str = "USERNAME";
pub(crate) const PASSWORD: &'static str = "PASSWORD";
pub(crate) const DBSERVER: &'static str = "DBSERVER";
pub(crate) const DATABASENAME: &'static str = "DATABASENAME";
pub(crate) const SELECT_TABLE_PART: &'static str = "SELECT DISTINCT * FROM {} WHERE {} IN ({})";

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriQueryKey {
        PId = 0x1,
        FId = 0x2,
        Table = 0x3,
        Template = 0x4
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
        BLANK = 0x7,
        NOTBLANK = 0x8,
    }
}

#[cfg(feature = "db_mssql")]
pub mod MsSqlWorker {
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use crate::Database::MsSql::Engine::MsSqlQueryFactory::buildSqlTableFilterQuery;
    use crate::Database::{FilterFunctionKey, LogicalConjunctionKey, SortRule, SELECT_TABLE_PART};
    use crate::Helper::Functions::to_static_str;
    use crate::Net::getUrlQueryValueByKey;
    use dyn_fmt::AsStrFormatExt;
    //use strfmt::Format;
    use welds::state::DbState;
    use welds::{Client, Row, WeldsError};
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;

    #[derive(Default)]
    pub struct ColumnSort {
        pub columnName: String, // Column name with rule of sorting
        pub rule: SortRule,     // rule: ascent, descent
    }

    impl ColumnSort {
        pub fn build(rules: &str) -> Option<Self> {
            let columnName = rules
                .split('+')
                .nth(0)
                .map(|s| s.to_string())
                .unwrap_or_default();
            if !columnName.is_empty() {
                let mut this = ColumnSort::default();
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
        pub rule: Vec<(
            (String, Option<FilterFunctionKey>),
            Option<LogicalConjunctionKey>,
        )>, // filter regex and releated filtering function
    }

    impl ColumnFilter {
        pub fn build(rules: &'static str) -> Option<Self> {
            let mut this = ColumnFilter::default();
            let mut rule = Vec::new();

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

    pub fn getSortQueryValueByKey(sortQuery: &str) -> Option<ColumnSort> {
        ColumnSort::build(sortQuery)
    }

    pub fn getFilterruleQueryValueByColumn(
        filterQuery: &'static str,
        filterKey: &str,
    ) -> Option<Vec<(String, ColumnFilter)>> {
        let filterResult = getUrlQueryValueByKey(filterQuery, filterKey).unwrap_or_default();
        if !filterResult.is_empty() {
            let trimmed = filterResult.trim_matches(&['[', ']'][..]);
            let columns = trimmed
                .split(",")
                .map(|s| s.trim().to_lowercase())
                .collect::<Vec<_>>();
            if !columns.is_empty() {
                let mut filterMap = Vec::new();

                for column in columns.iter() {
                    let colFilterRule =
                        getUrlQueryValueByKey(filterQuery, column).unwrap_or_default();
                    if !colFilterRule.is_empty() {
                        let columFilter = ColumnFilter::build(to_static_str(colFilterRule));
                        if let Some(filter) = columFilter {
                            filterMap.push((column.to_string(), filter));
                        }
                    }
                }

                if !filterMap.is_empty() {
                    return Some(filterMap);
                }
            }
        }

        None
    }

    pub async fn ReadAllTableDataForUserGroup<T>(
        tablename: &str,
        column: &str,
        elements: &str,
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let expression = SELECT_TABLE_PART.format(&[tablename, column, elements]);
        let userResult = fetchDataAsync::<T>(&expression, &[], connector).await?;
        Ok(userResult)
    }

    // pub async fn ReadAllUsersWithUsernames<T>(
    //     usernames: &Vec<String>,
    //     connector: &dyn Client,
    // ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    // where
    //     T: TryFrom<Row>,
    //     WeldsError: From<<T as TryFrom<Row>>::Error>,
    // {
    //     let usernameList = usernames
    //         .iter()
    //         .map(|x| format!("'{}'", x.to_string()))
    //         .collect::<Vec<_>>()
    //         .join(",");

    //     let tablename = "users";
    //     let column = "username";
    //     let expression = SELECT_TABLE_PART.format(&[tablename, column, usernameList.as_str()]);
    //     let userResult = fetchDataAsync::<T>(&expression, &[], connector).await?;
    //     Ok(userResult)
    // }

    pub async fn executeTableFilterQuery<T>(
        expressionEnvelope: Option<&String>,
        tablename: &str,
        column: &str,
        elements: &str,
        filterRules: Option<&Vec<(String, ColumnFilter)>>,
        sortColumn: Option<&ColumnSort>,
        startRow: Option<usize>,
        endRow: Option<usize>,
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let ref filterExpression = buildSqlTableFilterQuery(
            tablename,
            column,
            elements,
            filterRules,
            sortColumn,
            startRow,
            endRow,
        )?;

        crate::Logging::Logger::Log::Dump(
            "Generated sql script: {}",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&filterExpression],
        );

        let filterResult;

        if let Some(expression) = expressionEnvelope {
            // is for row counting
            filterResult = fetchDataAsync::<T>(expression, &[filterExpression], connector).await;
        } else {
            filterResult = fetchDataAsync::<T>(filterExpression, &[], connector).await;
        }

        filterResult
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
