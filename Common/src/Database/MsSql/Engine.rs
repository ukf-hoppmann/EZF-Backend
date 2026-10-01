//! MsSql Query Factory Module
//!
//! This module provides functions and helpers for building and executing SQL queries
//! against a Microsoft SQL Server database using the `welds` and `welds_connections` crates.
//!
//! # Features
//! - Query building with dynamic filters, sorting, and pagination
//! - Execution of queries and retrieval of results as typed or raw rows
//! - Mapping of filter functions and value types for flexible query construction
//!
//! # Constants
//! - Default column names, filter templates, and SQL placeholders for query construction
//!
//! # Public API
//! - `load_data`: Executes a query and returns deserialized results
//! - `load_data_sequentially`: Executes a query and returns raw rows
//! - `execute`: Executes a query and returns the execution result
//! - `build_query`: Builds a SQL query with optional filters, sorting, and pagination
//!
//! # Core Logic
//! - `build_filters_json`: Serializes filter rules into JSON for SQL parameterization
//! - `build_conditions`: Constructs filter conditions for queries
//! - `map_filter_function`: Maps filter function keys to SQL templates
//! - `resolve_value_type`: Determines the value type for a filter based on column and table
//!
//! # SQL Helpers
//! - `apply_filter_conditions_builder`: Injects filter conditions into the SQL builder
//! - `apply_sorting_builder`: Injects sorting logic into the SQL builder
//! - `apply_pagination_builder`: Injects pagination logic into the SQL builder
//!
//! # Usage
//! This module is intended for internal use within the database abstraction layer and
//! should be used with the `db_mssql` feature enabled.
#[cfg(feature = "db_mssql")]
pub mod ms_sql_query_factory {
    use crate::Database::SqlBuilder;
    use welds_connections::{ Param };
    use welds_connections::ExecuteResult;
    use welds_connections::row::MssqlRowWrapper;
    use crate::Database::MsSql::{ SequentiallyData };
    use welds::{ Client, Row, WeldsError, state::DbState };

    pub async fn load_data<T>(
        builder: &SqlBuilder,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let params: Vec<&(dyn Param + Sync)> = builder.params
            .iter()
            .map(|p| p.as_ref() as &(dyn Param + Sync))
            .collect();

        let rows = connector.fetch_rows(&builder.sql, &params).await?;

        rows.into_iter()
            .map(|r| T::try_from(r).map(DbState::db_loaded).map_err(WeldsError::from))
            .collect()
    }

    pub async fn load_data_sequentially<T>(
        builder: &SqlBuilder,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper>,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let params: Vec<&(dyn Param + Sync)> = builder.params
            .iter()
            .map(|p| p.as_ref() as &(dyn Param + Sync))
            .collect();

        let rows = connector.fetch_rows(&builder.sql, &params).await?;
        rows.into_iter()
            .map(|r| {
                let mssql_row = r.as_mssql_row();
                let row = mssql_row
                    .as_ref()
                    .ok_or_else(|| {
                        WeldsError::InsertFailed("Expected MSSQL row wrapper".to_string())
                    })?;

                T::try_from(row).map_err(|e| e.into())
            })
            .collect()
    }

    pub async fn execute(
        builder: &SqlBuilder,
        client: &dyn Client
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let params: Vec<&(dyn Param + Sync)> = builder.params
            .iter()
            .map(|p| p.as_ref() as &(dyn Param + Sync))
            .collect();
        let result = client.execute(&builder.sql, &params).await?;
        Ok(result)
    }
}
