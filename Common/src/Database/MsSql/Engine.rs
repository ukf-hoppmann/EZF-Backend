//! MsSqlQueryFactory module provides utilities for building and executing SQL queries
//! specifically tailored for Microsoft SQL Server (MsSQL) databases. It includes
//! functions for loading data, executing queries, and dynamically constructing
//! filter and sort conditions based on user-defined rules and filter structures.
//!
//! # Features
//! - Dynamic SQL query generation with support for filtering, sorting, and pagination.
//! - Serialization of filter conditions into JSON for flexible query construction.
//! - Error handling for invalid filter and sort rules.
//!
//! # Main Components
//! - `FilterStruct` and `Condition`: Data structures representing filter logic and conditions.
//! - `LoadData`: Asynchronously loads data from the database using a generated SQL query.
//! - `Execute`: Executes a SQL command and returns the result.
//! - `buildSqlTableFilterQuery`: Constructs the SQL query string by applying filters, sorting, and row limitations.
//! - Helper functions for building filter conditions and handling different column types.
//!
//! # Usage
//! This module is intended to be used internally by the database abstraction layer
//! when the `db_mssql` feature is enabled. It relies on types and traits from the
//! `welds` and `welds_connections` crates, as well as custom filter and sort rule
//! enums and structs defined elsewhere in the codebase.
//!
//! # Errors
//! Returns `WeldsError` for invalid filter or sort rules, mismatched filter conditions,
//! or invalid row limitations.
#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlQueryFactory {
    use crate::combine;
    use crate::Database::{
        Filter::{ FilterQuery::FilterRoot },
        FilterFunctionKey,
        FilterTableKey,
        LogicalConjunctionKey,
        MsSqlWorker::{ getFilterruleQueryValueByColumn, ColumnFilter, ColumnSort },
        PivotColumnType,
        SortRule,
    };
    use dyn_fmt::AsStrFormatExt;
    use serde::{ Deserialize, Serialize };
    use welds::{ Client, Row, WeldsError, state::DbState };
    use welds_connections::ExecuteResult;

    const TEXT_VALUE: &'static str = "textValue";
    const BOOL_VALUE: &'static str = "boolValue";
    const NUMBER_VALUE: &'static str = "numberValue";
    const ENUM_VALUE: &'static str = "enumValue";
    const DATETIME_VALUE: &'static str = "dateValue";
    const FORMFORM_VALUE: &'static str = "formFormValue";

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

    const STARTROW_PART: &'static str = "OFFSET {} ROWS";
    const ENDROW_PART: &'static str = "FETCH NEXT {} ROWS ONLY";

    const ORDER_BY_PART: &'static str = "ORDER BY {}";
    const SORT_ASC_PART: &'static str = combine!(ORDER_BY_PART, " ASC");
    const SORT_DESC_PART: &'static str = combine!(ORDER_BY_PART, " DESC");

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

    pub(crate) async fn LoadData<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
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
        client: &dyn Client
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let result = client.execute(sql, params).await?;
        Ok(result)
    }

    fn buildFilterQuerySequence(sqlQuery: &mut String, key: &'static str, value: Option<&str>) {
        if value.is_none() {
            *sqlQuery = sqlQuery.replace(&format!("{{{}}}", key), "");
        } else {
            *sqlQuery = sqlQuery.replace(&format!("{{{}}}", key), &value.as_ref().unwrap());
        }
    }

    fn buildFilterFunctionConditions(
        filterrules: &Vec<((String, Option<FilterFunctionKey>), Option<LogicalConjunctionKey>)>,
        valueType: &str,
        filterStruct: &mut FilterStruct
    ) -> anyhow::Result<(), WeldsError> {
        let mut index = 0;
        for (key, logical) in filterrules.iter() {
            let filterPart = match key.1 {
                Some(FilterFunctionKey::CONTAINS) => FILTER_CONTAINS_PART,
                Some(FilterFunctionKey::NOTCONTAINS) => FILTER_NOTCONTAINS_PART,
                Some(FilterFunctionKey::EQUALS) => FILTER_EQUALS_PART,
                Some(FilterFunctionKey::NOTEQUAL) => FILTER_NOTEQUAL_PART,
                Some(FilterFunctionKey::STARTSWITH) => FILTER_STARTSWITH_PART,
                Some(FilterFunctionKey::ENDSWITH) => FILTER_ENDSWITH_PART,
                Some(FilterFunctionKey::LESSTHAN) => FILTER_LESS_PART,
                Some(FilterFunctionKey::LESSTHANOREQUAL) => FILTER_LESS_OR_EQUAL_PART,
                Some(FilterFunctionKey::GREATERTHAN) => FILTER_GREATER_PART,
                Some(FilterFunctionKey::GREATERTHANOREQUAL) => FILTER_GREATER_OR_EQUAL_PART,
                Some(FilterFunctionKey::BLANK) => FILTER_BLANK_PART,
                Some(FilterFunctionKey::NOTBLANK) => FILTER_NOTBLANK_PART,
                _ => {
                    return Err(
                        WeldsError::Other(
                            anyhow::anyhow!("Filter function key is invalid: {:?}", key.1)
                        )
                    );
                } // fire an error if the key is not recognized
            };

            let partoptions = filterPart.split_once('|');
            if let Some(parts) = partoptions.as_ref() {
                let mut condition = Condition::default();
                condition.json_key = valueType.to_string();
                let substituteValue;
                if filterStruct.column_label.eq("STATIC") {
                    substituteValue = key.0.as_str();
                } else {
                    substituteValue = match condition.json_key.as_str() {
                        BOOL_VALUE =>
                            match &key.0[..] {
                                "true" => "1",
                                "false" => "0",
                                _ => {
                                    return Err(
                                        WeldsError::Other(
                                            anyhow::anyhow!("Boolean value is invalid: {}", key.0)
                                        )
                                    );
                                }
                            }
                        FORMFORM_VALUE | TEXT_VALUE | DATETIME_VALUE | NUMBER_VALUE | ENUM_VALUE =>
                            &key.0,
                        _ => &key.0,
                    };
                }
                condition.operator = parts.0.to_string();
                if parts.1.is_empty() {
                    condition.value = None;
                } else {
                    condition.value = Some(parts.1.format(&[substituteValue]));
                }
                filterStruct.conditions.push(condition);
            }
            if index > 0 {
                if let Some(logicalConjunction) = logical.as_ref() {
                    filterStruct.logic = Some(match logicalConjunction {
                        LogicalConjunctionKey::AND => "AND".to_string(),
                        LogicalConjunctionKey::OR => "OR".to_string(),
                        _ => {
                            return Err(
                                WeldsError::Other(
                                    anyhow::anyhow!(
                                        "Logical conjunction key is invalid: {:?}",
                                        logicalConjunction
                                    )
                                )
                            );
                        }
                    });
                }
            }
            index += 1;
        }

        Ok(())
    }

    fn buildSqlTableFilterQueryById(
        rootRules: &Vec<(String, ColumnFilter)>,
        filterConjunctions: Option<&Vec<String>>,
        filters: &mut Vec<String>
    ) -> anyhow::Result<bool, WeldsError> {
        let foundFilterRules = rootRules
            .iter()
            .filter(|x| { x.1.type_field.eq(&PivotColumnType::Id.to_string().to_lowercase()) })
            .collect::<Vec<_>>();

        if !foundFilterRules.is_empty() {
            if
                filterConjunctions.is_some() &&
                rootRules.len() - 1 != filterConjunctions.as_ref().unwrap().len()
            {
                return Err(
                    WeldsError::Other(
                        anyhow::anyhow!(
                            "The number of filter conditions does not match the number of filter rules"
                        )
                    )
                );
            }

            if !foundFilterRules.is_empty() {
                let mut index = 0;
                for (columnLabel, filter) in foundFilterRules.iter() {
                    let ref mut filterStruct = FilterStruct::default();
                    filterStruct.column_label = columnLabel.clone();
                    if
                        filterConjunctions.is_some() &&
                        !filterConjunctions.as_ref().unwrap().is_empty()
                    {
                        let logic;
                        if 0 == index {
                            logic = match filterConjunctions.as_ref().unwrap().iter().nth(0) {
                                Some(logical) => Some(logical.clone()),
                                None => None,
                            };
                        } else {
                            logic = match
                                filterConjunctions
                                    .as_ref()
                                    .unwrap()
                                    .iter()
                                    .nth(index - 1)
                            {
                                Some(logical) => Some(logical.clone()),
                                None => None,
                            };
                        }

                        filterStruct.logic = logic;
                    }

                    let tableCode = filter.table.to_uppercase().parse::<FilterTableKey>();
                    let valueType = match tableCode {
                        Ok(FilterTableKey::STR) => TEXT_VALUE,
                        Ok(FilterTableKey::DATE) => DATETIME_VALUE,
                        Ok(FilterTableKey::BOOL) => BOOL_VALUE,
                        Ok(FilterTableKey::INTEGER) => NUMBER_VALUE,
                        Ok(FilterTableKey::FLOAT) => NUMBER_VALUE,
                        Ok(FilterTableKey::ENUM) => ENUM_VALUE,
                        Ok(FilterTableKey::FORM) => FORMFORM_VALUE,
                        _ => {
                            return Err(
                                WeldsError::Other(
                                    anyhow::anyhow!(
                                        "Filter table key is invalid: {:?}",
                                        filter.table
                                    )
                                )
                            );
                        }
                    };

                    buildFilterFunctionConditions(&filter.rule, valueType, filterStruct)?;
                    let strRepresentation = serde_json::to_string(filterStruct);
                    if let Ok(representation) = strRepresentation.as_ref() {
                        filters.push(representation.clone());
                    }

                    index += 1;
                }
            }
        }

        Ok(!foundFilterRules.is_empty())
    }

    fn buildSqlTableFilterQueryByName(
        rootRules: &Vec<(String, ColumnFilter)>,
        filterConjunctions: Option<&Vec<String>>,
        filters: &mut Vec<String>
    ) -> anyhow::Result<bool, WeldsError> {
        let foundFilterRules = rootRules
            .iter()
            .filter(|x| { x.1.type_field.eq(&PivotColumnType::Name.to_string().to_lowercase()) })
            .collect::<Vec<_>>();

        if !foundFilterRules.is_empty() {
            if
                filterConjunctions.is_some() &&
                rootRules.len() - 1 != filterConjunctions.as_ref().unwrap().len()
            {
                return Err(
                    WeldsError::Other(
                        anyhow::anyhow!(
                            "The number of id filter conditions does not match the number of filter rules"
                        )
                    )
                );
            }

            if !foundFilterRules.is_empty() {
                let mut index = 0;
                for (columnLabel, filter) in foundFilterRules.iter() {
                    let valueType = columnLabel.to_string();
                    let ref mut filterStruct = FilterStruct::default();
                    filterStruct.column_label = "STATIC".to_string();
                    if
                        filterConjunctions.is_some() &&
                        !filterConjunctions.as_ref().unwrap().is_empty()
                    {
                        let logic;
                        if 0 == index {
                            logic = match filterConjunctions.as_ref().unwrap().iter().nth(0) {
                                Some(logical) => Some(logical.clone()),
                                None => None,
                            };
                        } else {
                            logic = match
                                filterConjunctions
                                    .as_ref()
                                    .unwrap()
                                    .iter()
                                    .nth(index - 1)
                            {
                                Some(logical) => Some(logical.clone()),
                                None => None,
                            };
                        }

                        filterStruct.logic = logic;
                    }

                    buildFilterFunctionConditions(&filter.rule, &valueType, filterStruct)?;
                    let strRepresentation = serde_json::to_string(filterStruct);
                    if let Ok(representation) = strRepresentation.as_ref() {
                        filters.push(representation.clone());
                    }
                    index += 1;
                }
            }
        }

        Ok(!foundFilterRules.is_empty())
    }

    pub(crate) fn buildSqlTableFilterQuery(
        sqlQuery: &mut String,
        runFilters: bool,
        filterQuery: Option<&FilterRoot>
    ) -> anyhow::Result<String, WeldsError> {
        let mut filterConjunctions = None;
        let mut filterrules = None;

        if runFilters && filterQuery.is_some() {
            filterrules = getFilterruleQueryValueByColumn(
                filterQuery.unwrap(),
                &mut filterConjunctions
            );
        }

        if runFilters {
            if let Some(filterRoot) = filterQuery {
                let ref mut filters = Vec::new();
                let mut hasBuildFilterrulesQuery = 0;
                if let Some(filterRules) = filterrules.as_ref() {
                    let hasFilterById = buildSqlTableFilterQueryById(
                        &filterRules,
                        filterConjunctions.as_ref(),
                        filters
                    )?;

                    hasBuildFilterrulesQuery += hasFilterById as usize;

                    let hasFilterByName = buildSqlTableFilterQueryByName(
                        &filterRules,
                        filterConjunctions.as_ref(),
                        filters
                    )?;

                    hasBuildFilterrulesQuery += hasFilterByName as usize;
                }

                if hasBuildFilterrulesQuery > 0 {
                    let filterConditions = filters
                        .iter()
                        .map(|x| x.clone())
                        .collect::<Vec<_>>()
                        .join(",");
                    buildFilterQuerySequence(
                        sqlQuery,
                        FILTER_CONDITION_KEY,
                        Some(&filterConditions)
                    );
                } else {
                    buildFilterQuerySequence(sqlQuery, FILTER_CONDITION_KEY, None);
                }

                let mut sortColumn: Option<ColumnSort> = None;
                let ref mut orderingBy = String::default();
                if let Some(sorting) = filterRoot.tablefilterquery.properties.sorting.as_ref() {
                    sortColumn = ColumnSort::build(
                        &sorting.type_field,
                        &format!("{}+{}", sorting.column, sorting.order)
                    );
                    if let Some(sort) = sortColumn.as_ref() {
                        let sortRule = match sort.rule {
                            SortRule::ASC => SORT_ASC_PART,
                            SortRule::DESC => SORT_DESC_PART,
                            _ => {
                                return Err(
                                    WeldsError::Other(
                                        anyhow::anyhow!("Sort rule was invalid: is {}", sort.rule)
                                    )
                                );
                            }
                        };
                        *orderingBy = sortRule.format(
                            &[format!("{}.{}", VALUE_PREFIX, &sort.columnName)]
                        );
                        if sort.type_field.eq(&PivotColumnType::Id.to_string().to_lowercase()) {
                            *orderingBy = sortRule.format(
                                &[format!("{}.[{}]", VALUE_PREFIX, &sort.columnName)]
                            );
                        }
                    }
                }

                let mut rowLimitations = string_builder::Builder::default();
                let mut startrow = 1;
                if let Some(start) = filterRoot.tablefilterquery.properties.startrow.as_ref() {
                    startrow = start.minimum;
                    if startrow < 1 {
                        startrow = 1;
                    }

                    if startrow >= 1 {
                        let offset = STARTROW_PART.format(&[&(startrow - 1).to_string()]);
                        rowLimitations.append(format!("{}\n", offset));
                    } else {
                        return Err(
                            WeldsError::Other(
                                anyhow::anyhow!(
                                    "Start row must not less then 1 but is {}",
                                    startrow
                                )
                            )
                        );
                    }
                }

                if let Some(endrow) = filterRoot.tablefilterquery.properties.endrow.as_ref() {
                    if endrow.maximum >= startrow {
                        let fetchNext = ENDROW_PART.format(
                            &[&(endrow.maximum - startrow + 1).to_string()]
                        );
                        rowLimitations.append(format!("\t\t{}\n", fetchNext));
                    } else {
                        return Err(
                            WeldsError::Other(
                                anyhow::anyhow!(
                                    "End row must not less then startrow but is {}",
                                    endrow.maximum
                                )
                            )
                        );
                    }
                }

                if sortColumn.is_some() {
                    buildFilterQuerySequence(sqlQuery, ORDERING_KEY, Some(orderingBy));
                } else {
                    let ref orderBy = ORDER_BY_PART.format(
                        &[format!("{}.{}", VALUE_PREFIX, &DEFAULT_ORDER_COLUMN)]
                    );
                    buildFilterQuerySequence(sqlQuery, ORDERING_KEY, Some(orderBy));
                }

                buildFilterQuerySequence(
                    sqlQuery,
                    ROW_LIMITATION_KEY,
                    Some(&rowLimitations.string().unwrap_or_default())
                );
            }
        }

        Ok(sqlQuery.clone())
    }
}
