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
pub(crate) mod ms_sql_query_factory {
    use crate::Database::MsSql::SequentiallyData;
    use crate::Database::{ Condition, FilterStruct, SqlBuilder, ValueType };
    use crate::Database::{
        Filter::{ FilterQuery::FilterRoot },
        FilterFunctionKey,
        FilterTableKey,
        LogicalConjunctionKey,
        MsSqlWorker::{ getFilterruleQueryValueByColumn, ColumnFilter, ColumnSort },
        PivotColumnType,
        SortRule,
    };
    use welds::{ Client, Row, WeldsError, state::DbState };
    use welds_connections::ExecuteResult;
    use welds_connections::row::MssqlRowWrapper;
    use welds_connections::{ Param };

    // =========================
    // Constants
    // =========================

    const DEFAULT_ORDER_COLUMN: &'static str = "Id";
    const ROW_LIMITATION_KEY: &'static str = "rowlimitation";
    const FILTER_CONDITION_KEY: &'static str = "filterconditions";
    const ORDERING_KEY: &'static str = "ordering";
    const VALUE_PREFIX: &'static str = "final";

    const FILTER_CONTAINS_PART: &'static str = "LIKE|%{}%";
    const FILTER_NOTCONTAINS_PART: &'static str = "NOT LIKE|%{}%";
    const FILTER_EQUALS_PART: &'static str = "=|{}";
    const FILTER_NOTEQUAL_PART: &'static str = "!=|{}";
    const FILTER_STARTSWITH_PART: &'static str = "LIKE|{}%";
    const FILTER_ENDSWITH_PART: &'static str = "LIKE|%{}";
    const FILTER_LESS_PART: &'static str = "<|{}";
    const FILTER_LESS_OR_EQUAL_PART: &'static str = "<=|{}";
    const FILTER_GREATER_PART: &'static str = ">|{}";
    const FILTER_GREATER_OR_EQUAL_PART: &'static str = ">=|{}";
    const FILTER_BLANK_PART: &'static str = "IS NULL|";
    const FILTER_NOTBLANK_PART: &'static str = "IS NOT NULL|";

    // =========================
    // Public API
    // =========================

    pub(crate) async fn load_data<T>(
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

    pub(crate) async fn load_data_sequentially<T>(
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
                let row = mssql_row.as_ref().ok_or_else(|| {
                    WeldsError::InsertFailed("Expected MSSQL row wrapper".to_string())
                })?;

                T::try_from(row).map_err(|e| e.into())
            })
            .collect()
    }

    pub(crate) async fn execute(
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

    pub(crate) fn build_query(
        base_sql: &str,
        run_filters: bool,
        filter_query: Option<&FilterRoot>
    ) -> anyhow::Result<SqlBuilder, WeldsError> {
        let mut builder = SqlBuilder::new(base_sql);

        if !run_filters {
            return Ok(builder);
        }

        let root = match filter_query {
            Some(r) => r,
            None => {
                return Ok(builder);
            }
        };

        let mut conjunctions = None;
        let rules = getFilterruleQueryValueByColumn(root, &mut conjunctions);

        let ref filter_json = match rules.as_ref() {
            Some(rules) => {
                let filters = build_filters_json(rules, conjunctions.as_deref())?;
                let valueOption = if filters.is_empty() { None } else { Some(filters.join(",")) };
                let value = match valueOption {
                    Some(v) => v,
                    None => String::default(),
                };
                value
            }
            None => String::default(),
        };

        apply_filter_conditions_builder(&mut builder, filter_json);
        apply_sorting_builder(&mut builder, root)?;
        apply_pagination_builder(&mut builder, root)?;

        Ok(builder)
    }

    // =========================
    // Core logic
    // =========================

    fn build_filters_json(
        rules: &[(String, ColumnFilter)],
        conjunctions: Option<&[String]>
    ) -> anyhow::Result<Vec<String>, WeldsError> {
        let mut vec = Vec::with_capacity(rules.len());

        for (index, (column_label, filter)) in rules.iter().enumerate() {
            let mut fs = FilterStruct::default();

            let filter_type = filter.type_field.to_uppercase();

            fs.column_label = if filter_type == PivotColumnType::NAME.to_string().to_uppercase() {
                "STATIC".into()
            } else {
                column_label.clone()
            };

            fs.logic = conjunctions.and_then(|c| c.get(index.saturating_sub(1)).cloned());

            let filter_type = filter.type_field.parse::<PivotColumnType>();
            let value_type = resolve_value_type(
                filter_type.unwrap_or(PivotColumnType::Unknown),
                column_label,
                &filter.table
            )?;

            build_conditions(&filter.rule, &value_type, &mut fs)?;

            let value = match serde_json::to_string(&fs) {
                Ok(it) => it,
                Err(err) => {
                    return Err(WeldsError::InsertFailed(err.to_string()));
                }
            };

            vec.push(value);
        }

        Ok(vec)
    }

    fn build_conditions(
        rules: &Vec<((String, Option<FilterFunctionKey>), Option<LogicalConjunctionKey>)>,
        value_type: &ValueType,
        fs: &mut FilterStruct
    ) -> anyhow::Result<(), WeldsError> {
        for (value, _) in rules.iter() {
            let (raw, key) = value;

            let filter = key
                .as_ref()
                .ok_or_else(|| WeldsError::Other(anyhow::anyhow!("Missing filter function")))?;

            let template = map_filter_function(filter)?;
            let (op, pattern) = template
                .split_once('|')
                .ok_or_else(|| WeldsError::Other(anyhow::anyhow!("Invalid filter template")))?;

            let mut cond = Condition::default();
            cond.json_key = value_type.as_str().to_string();
            cond.operator = op.to_string();

            let transformed_value = match value_type {
                ValueType::Bool => {
                    match raw.to_lowercase().as_str() {
                        "true" => "1".to_string(),
                        "false" => "0".to_string(),
                        _ => {
                            return Err(
                                WeldsError::Other(anyhow::anyhow!("Invalid boolean value: {}", raw))
                            );
                        }
                    }
                }
                _ => raw.clone(),
            };

            cond.value = if pattern.is_empty() {
                None
            } else {
                Some(pattern.replace("{}", &transformed_value))
            };

            fs.conditions.push(cond);
        }

        Ok(())
    }

    fn map_filter_function(key: &FilterFunctionKey) -> anyhow::Result<&'static str, WeldsError> {
        Ok(match key {
            FilterFunctionKey::CONTAINS => FILTER_CONTAINS_PART,
            FilterFunctionKey::NOTCONTAINS => FILTER_NOTCONTAINS_PART,
            FilterFunctionKey::EQUALS => FILTER_EQUALS_PART,
            FilterFunctionKey::NOTEQUAL => FILTER_NOTEQUAL_PART,
            FilterFunctionKey::STARTSWITH => FILTER_STARTSWITH_PART,
            FilterFunctionKey::ENDSWITH => FILTER_ENDSWITH_PART,
            FilterFunctionKey::LESSTHAN => FILTER_LESS_PART,
            FilterFunctionKey::LESSTHANOREQUAL => FILTER_LESS_OR_EQUAL_PART,
            FilterFunctionKey::GREATERTHAN => FILTER_GREATER_PART,
            FilterFunctionKey::GREATERTHANOREQUAL => FILTER_GREATER_OR_EQUAL_PART,
            FilterFunctionKey::BLANK => FILTER_BLANK_PART,
            FilterFunctionKey::NOTBLANK => FILTER_NOTBLANK_PART,
            _ => {
                return Err(WeldsError::Other(anyhow::anyhow!("Invalid filter function")));
            }
        })
    }

    fn resolve_value_type(
        filter_type: PivotColumnType,
        column_label: &str,
        table: &str
    ) -> anyhow::Result<ValueType, WeldsError> {
        let result = match filter_type {
            PivotColumnType::NAME => Ok(ValueType::Static(column_label.to_string())),
            PivotColumnType::ID => {
                let table_code = table.to_uppercase().parse::<FilterTableKey>();
                let result = match table_code {
                    Ok(FilterTableKey::STR) => Ok(ValueType::Text),
                    Ok(FilterTableKey::DATE) => Ok(ValueType::DateTime),
                    Ok(FilterTableKey::BOOL) => Ok(ValueType::Bool),
                    Ok(FilterTableKey::INTEGER | FilterTableKey::FLOAT) => Ok(ValueType::Number),
                    Ok(FilterTableKey::ENUM) => Ok(ValueType::Enum),
                    Ok(FilterTableKey::FORM) => Ok(ValueType::Form),
                    _ => Err(WeldsError::Other(anyhow::anyhow!("Invalid table key: {}", table))),
                };
                result
            }
            PivotColumnType::Unknown =>
                Err(WeldsError::Other(anyhow::anyhow!("Unknown filter type"))),
        };

        result
    }

    // =========================
    // SQL Helpers
    // =========================
    fn apply_filter_conditions_builder(builder: &mut SqlBuilder, value: &str) {
        builder.replace(FILTER_CONDITION_KEY, value);
    }

    fn apply_sorting_builder(
        builder: &mut SqlBuilder,
        root: &FilterRoot
    ) -> anyhow::Result<(), WeldsError> {
        let order = root.tablefilterquery.properties.sorting
            .as_ref()
            .and_then(|s| {
                ColumnSort::build(&s.type_field, &format!("{}+{}", s.column, s.order))
            })
            .map(|sort| {
                let direction = match sort.rule {
                    SortRule::ASC => "ASC",
                    SortRule::DESC => "DESC",
                    _ => {
                        return None;
                    }
                };

                if sort.type_field.eq(&PivotColumnType::ID.to_string().to_lowercase()) {
                    Some(
                        format!(
                            "ORDER BY {}.{} {}",
                            VALUE_PREFIX,
                            format!("[{}]", sort.columnName),
                            direction
                        )
                    )
                } else {
                    Some(format!("ORDER BY {}.{} {}", VALUE_PREFIX, sort.columnName, direction))
                }
            })
            .flatten();

        let fallback = format!("{}.{}", VALUE_PREFIX, DEFAULT_ORDER_COLUMN);

        builder.replace(
            ORDERING_KEY,
            order.unwrap_or_else(|| format!("ORDER BY {}", fallback)).as_str()
        );

        Ok(())
    }

    fn apply_pagination_builder(
        builder: &mut SqlBuilder,
        root: &FilterRoot
    ) -> anyhow::Result<(), WeldsError> {
        let mut sql = String::new();

        if let Some(start) = &root.tablefilterquery.properties.startrow {
            sql.push_str(&format!("OFFSET {} ROWS\n", start.minimum));
        }

        if let Some(end) = &root.tablefilterquery.properties.endrow {
            sql.push_str(&format!("FETCH NEXT {} ROWS ONLY", end.maximum));
        }

        builder.replace(ROW_LIMITATION_KEY, &sql);

        Ok(())
    }
}
