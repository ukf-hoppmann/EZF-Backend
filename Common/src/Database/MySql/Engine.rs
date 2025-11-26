//! This module provides utility functions for building and executing MySQL queries
//! using SQL templates and dynamic parameters. It is enabled with the `db_mysql` feature.
//!
//! # Constants
//! - `SQL_VALUE_PLACEHOLDER`: The base string used for parameter placeholders in SQL templates.
//! - `LIMIT_PLACEHOLDER`: The placeholder string for optional SQL LIMIT clauses.
//! - `WHERECLAUSE_PLACEHOLDER`: The placeholder string for optional SQL WHERE clauses.
//!
//! # Functions
//!
//! ## BuildSqlExpression
//! Builds a SQL query string by formatting a template with provided parameters.
//!
//! - `resourceOption`: An optional reference to a SQL template string containing placeholders.
//! - `params`: A vector of parameter values to substitute into the template.
//!
//! Returns a formatted SQL query string on success, or an error if the resource is not provided.
//!
//! ## LoadData
//! Asynchronously loads data from a MySQL database using a formatted SQL query.
//!
//! - `resourceOption`: An optional reference to a SQL template string containing placeholders.
//! - `sqlWhereclauseOption`: An optional reference to a WHERE clause string.
//! - `sqlLimitOption`: An optional reference to a LIMIT clause string.
//! - `connector`: A mutable reference to a `MysqlClient` for database access.
//!
//! Returns a vector of deserialized rows of type `T` on success, or a database error otherwise.
//!
//! # Type Parameters
//! - `T`: The type to deserialize each row into. Must implement `FromRow`, `Unpin`, `Send`, and `Sync`.
#[cfg(feature = "db_mysql")]
pub(crate) mod MySqlQueryFactory {
    use sqlx::prelude::FromRow;
    use std::collections::HashMap;
    use strfmt::strfmt;
    use welds_connections::mysql::MysqlClient;

    const SQL_VALUE_PLACEHOLDER: &'static str = "parameter";
    const LIMIT_PLACEHOLDER: &'static str = "OPTIONAL_LIMIT";
    const WHERECLAUSE_PLACEHOLDER: &'static str = "OPTIONAL_WHERECLAUSE";

    pub(crate) fn BuildSqlExpression(
        resourceOption: Option<&String>,
        params: Vec<&str>,
    ) -> anyhow::Result<String, ()> {
        if let Some(resource) = resourceOption {
            let mut index: usize = 1;
            let mut vars = HashMap::default();
            for param in params.iter() {
                vars.insert(format!("{}{}", SQL_VALUE_PLACEHOLDER, index), *param);
                index += 1;
            }

            let queryTemplate = strfmt(resource, &vars).unwrap_or_default();
            return Ok(queryTemplate);
        }

        Err(())
    }

    pub(crate) async fn LoadData<T>(
        resourceOption: Option<&String>,
        sqlWhereclauseOption: Option<&String>,
        sqlLimitOption: Option<&String>,
        connector: &mut MysqlClient,
    ) -> anyhow::Result<Vec<T>, welds_connections::Error>
    where
        T: for<'r> FromRow<'r, sqlx::mysql::MySqlRow> + Unpin + Send + Sync,
    {
        if let Some(resource) = resourceOption {
            let mut whereClause = String::default();
            let mut limitation = String::default();

            if let Some(sqlWhereclause) = sqlWhereclauseOption {
                whereClause = sqlWhereclause.to_string();
            }

            if let Some(sqlLimitClause) = sqlLimitOption {
                limitation = sqlLimitClause.to_string();
            }

            let mut vars = HashMap::default();
            vars.insert(WHERECLAUSE_PLACEHOLDER.to_string(), whereClause);
            vars.insert(LIMIT_PLACEHOLDER.to_string(), limitation);
            let queryTemplate = strfmt(resource, &vars).unwrap_or_default();

            let connector = connector.as_sqlx_pool();
            let results = sqlx::query_as::<_, T>(&queryTemplate)
                .fetch_all(connector)
                .await;
            if let Ok(pizData) = results {
                return Ok(pizData);
            } else {
                return Err(results.err().unwrap().into());
            }
        }

        Err(welds_connections::Error::RowNowFound)
    }
}
