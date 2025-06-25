//! This module provides utility functions for executing queries and loading data from a database
//! using the `welds` ORM and `welds_connections`.
//!
//! # Functions
//!
//! - `LoadData<T>`: Executes a SQL query and loads the resulting rows into a vector of `DbState<T>`,
//!   where `T` implements `TryFrom<Row>`. Returns an error if the query fails or if any row cannot
//!   be converted to `T`.
//!
//! - `Execute`: Executes a SQL statement (such as INSERT, UPDATE, or DELETE) and returns the result
//!   as an `ExecuteResult`. Returns an error if the execution fails.
//!
//! # Parameters
//!
//! Both functions accept:
//! - `sql`: The SQL query or statement to execute.
//! - `params`: The parameters to bind to the SQL statement.
//! - `connector`/`client`: The database client to use for execution.
//!
//! # Errors
//!
//! Both functions return a `Result` that may contain a `WeldsError` if the operation fails.
//#[cfg(feature = "odbc")]

#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlQueryFactory {
    use welds::{state::DbState, Client, Row, WeldsError};
    use welds_connections::ExecuteResult;

    pub(crate) async fn LoadData<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row>,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let rows = connector.fetch_rows(sql, params).await?;
        let mut objs = Vec::default();
        for row in rows {
            let obj = T::try_from(row)?;
            objs.push(DbState::db_loaded(obj));
        }
        Ok(objs)
    }

    pub(crate) async fn Execute(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        client: &dyn Client,
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let result = client.execute(sql, params).await?;
        Ok(result)
    }
}
