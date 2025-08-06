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
    use crate::Database::{
        FilterFunctionKey,
        MsSql::{
            ENDROW_PART, FILTER_BLANK_PART, FILTER_CONTAINS_PART, FILTER_ENDSWITH_PART,
            FILTER_EQUALS_PART, FILTER_NOTBLANK_PART, FILTER_NOTCONTAINS_PART,
            FILTER_NOTEQUAL_PART, FILTER_STARTSWITH_PART, ORDER_BY_PART, SORT_ASC_PART,
            SORT_DESC_PART, STARTROW_PART,
        },
        MsSqlWorker::{ColumnFilter, ColumnSort},
        SortRule, SELECT_TABLE_PART, WHERE_PART,
    };
    use dyn_fmt::AsStrFormatExt;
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

    pub(crate) fn buildSqlTableFilterQuery(
        tablename: &str,
        filterRules: Option<&Vec<(String, ColumnFilter)>>,
        sortColumn: Option<&ColumnSort>,
        startRow: Option<usize>,
        endRow: Option<usize>,
    ) -> anyhow::Result<String, WeldsError> {
        let mut builder = string_builder::Builder::default();
        let sqlSelectionHeader = SELECT_TABLE_PART.format(&[tablename]);
        builder.append(sqlSelectionHeader);

        if let Some(filterRules) = filterRules {
            let mut filterRun = 0;
            let mut prevColumn: Option<String> = None;
            builder.append(format!("\n{}\n", WHERE_PART));
            builder.append("(");
            for (column, filter) in filterRules.iter() {
                if prevColumn.is_some() && !prevColumn.as_ref().unwrap().eq(column) {
                    builder.append(")\nAND (");
                }
                for (key, logical) in filter.rule.iter() {
                    let filterPart = match key.1 {
                        Some(FilterFunctionKey::CONTAINS) => FILTER_CONTAINS_PART,
                        Some(FilterFunctionKey::NOTCONTAINS) => FILTER_NOTCONTAINS_PART,
                        Some(FilterFunctionKey::EQUALS) => FILTER_EQUALS_PART,
                        Some(FilterFunctionKey::NOTEQUAL) => FILTER_NOTEQUAL_PART,
                        Some(FilterFunctionKey::STARTSWITH) => FILTER_STARTSWITH_PART,
                        Some(FilterFunctionKey::ENDSWITH) => FILTER_ENDSWITH_PART,
                        Some(FilterFunctionKey::BLANK) => &FILTER_BLANK_PART.format(&[column]),
                        Some(FilterFunctionKey::NOTBLANK) => {
                            &FILTER_NOTBLANK_PART.format(&[column])
                        }
                        _ => {
                            return Err(WeldsError::Other(anyhow::anyhow!(
                                "Filter function key is invalid: {:?}",
                                key.1
                            )))
                        } // fire an error if the key is not recognized
                    };

                    let filterComplete = filterPart.format(&[&key.0]);
                    if 0 == filterRun {
                        filterRun += 1;
                        builder.append(format!("({} {})", column, filterComplete));
                    } else {
                        if logical.is_none() {
                            builder.append(format!("({} {})", column, filterComplete));
                        } else {
                            builder.append(format!(
                                " {} ({} {})",
                                logical.unwrap().to_string().to_uppercase(),
                                column,
                                filterComplete
                            ));
                        }
                    }
                }

                prevColumn = Some(column.to_string());
            }
            builder.append(")");
        }

        if let Some(sort) = sortColumn.as_ref() {
            let sortRule = match sort.rule {
                SortRule::ASC => SORT_ASC_PART,
                SortRule::DESC => SORT_DESC_PART,
                _ => {
                    return Err(WeldsError::Other(anyhow::anyhow!(
                        "Sort rule is invalid: is {}",
                        sort.rule
                    )));
                }
            };
            let sortComplete = sortRule.format(&[&sort.columnName]);
            builder.append(format!("\n{}", sortComplete));
        }

        let mut startrow = 1;
        if let Some(start) = startRow {
            startrow = start;
            if startrow < 1 {
                startrow = 1;
            }

            if startrow >= 1 {
                let offset = STARTROW_PART.format(&[&(startrow - 1).to_string()]);
                if sortColumn.is_some() {
                    builder.append(format!("\n{}", offset));
                } else {
                    let orderBy = ORDER_BY_PART.format(&["id"]);
                    builder.append(format!("\n{}\n{}", orderBy, offset));
                }
            } else {
                return Err(WeldsError::Other(anyhow::anyhow!(
                    "Start row must not less then 1 but is {}",
                    startrow
                )));
            }
        }

        if let Some(endrow) = endRow {
            if endrow >= startrow {
                let fetchNext = ENDROW_PART.format(&[&(endrow - startrow + 1).to_string()]);
                builder.append(format!("\n{}", fetchNext));
            } else {
                return Err(WeldsError::Other(anyhow::anyhow!(
                    "End row must not less then startrow but is {}",
                    endrow
                )));
            }
        }

        Ok(builder.string().unwrap())
    }
}
