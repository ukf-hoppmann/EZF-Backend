//! This module provides functions for building dynamic SQL queries for filtering and sorting data in Microsoft SQL Server (MsSql) views.
//!
//! # Features
//! - Constructs SQL filter conditions based on various filter rules and logical conjunctions.
//! - Supports filtering by both column IDs and column names, with type-specific handling (e.g., string, date, boolean, number, enum).
//! - Generates SQL for sorting, including custom sort declarations and joining sorted values.
//! - Handles pagination via start row and end row limitations.
//! - Integrates with application-specific filter and sort rule types.
//!
//! # Key Functions
//! - `buildSqlTableFilterQuery`: Main entry point to build a SQL query string with filters, sorting, and pagination.
//! - `buildSqlTableFilterQueryById`: Builds filter conditions for columns identified by ID.
//! - `buildSqlTableFilterQueryByName`: Builds filter conditions for columns identified by name.
//! - `buildFilterFunctionConditions`: Constructs SQL fragments for filter functions (e.g., equals, contains, greater than).
//! - `buildFilterQuerySequence`: Utility to replace placeholders in the SQL template with generated query parts.
//!
//! # Errors
//! Returns `WeldsError` if filter or sort rules are invalid, or if there is a mismatch in the number of filter rules and conjunctions.
//!
//! # Usage
//! This module is intended for internal use within the database abstraction layer and is only compiled when the `db_mssql` feature is enabled.
#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlQueryFactory {
    use std::collections::HashMap;

    use crate::Database::{
        Filter::{
            FilterQuery::FilterRoot,
            SqlScripts::{
                getViewFilterPartQuery, BOOL_VALUE, DATETIME_VALUE, ENUM_VALUE, NUMBER_VALUE,
                QUERY_VIEWFILTERPART_SORTING, TEXT_VALUE,
            },
        },
        FilterFunctionKey, FilterTableKey, LogicalConjunctionKey,
        MsSql::{
            ENDROW_PART, FILTER_BLANK_PART, FILTER_CONTAINS_PART, FILTER_ENDSWITH_PART,
            FILTER_EQUALS_PART, FILTER_GREATER_OR_EQUAL_PART, FILTER_GREATER_PART,
            FILTER_LESS_OR_EQUAL_PART, FILTER_LESS_PART, FILTER_NOTBLANK_PART,
            FILTER_NOTCONTAINS_PART, FILTER_NOTEQUAL_PART, FILTER_STARTSWITH_PART, ORDER_BY_PART,
            SORT_ASC_PART, SORT_DESC_PART, STARTROW_PART,
        },
        MsSqlWorker::{getFilterruleQueryValueByColumn, ColumnFilter, ColumnSort},
        PivotColumnType, SortRule,
    };
    use dyn_fmt::AsStrFormatExt;
    use strfmt::strfmt;
    use welds::WeldsError;

    const SORT_DECLERATIONS_KEY: &'static str = "sort_declarations";
    const ROW_LIMITATION_KEY: &'static str = "row_limitation";
    const VALUE_FILTER_KEY: &'static str = "valuefilter";
    const ORDERING_KEY: &'static str = "ordering";
    const SORT_JOINING_KEY: &'static str = "sort_joining";
    const SELECT_SORTING_VALUE_KEY: &'static str = "select_sorting_value";

    const VALUE_PREFIX: &'static str = "pvv";
    const SORT_VALUE_ORDER: &'static str = "sorting.value";

    const SORT_JOINING_STATEMENT: &'static str = r"LEFT JOIN @sortedvalues sorting ON sorting.patId = {}.patientId 
        AND sorting.process_value_id = {}.process_value_id";
    const DEFAULT_ORDER_STATEMENT: &'static str = "formPos, fieldPos";

    fn buildFilterQuerySequence(sqlQuery: &mut String, key: &'static str, value: Option<&str>) {
        if value.is_none() {
            *sqlQuery = sqlQuery.replace(&format!("{{{}}}\n", key), "\n");
        } else {
            *sqlQuery = sqlQuery.replace(
                &format!("{{{}}}\n", key),
                &format!("{}\n", value.as_ref().unwrap()),
            );
        }
    }

    fn buildFilterFunctionConditions(
        valueType: &str,
        filterrules: &Vec<(
            (String, Option<FilterFunctionKey>),
            Option<LogicalConjunctionKey>,
        )>,
        conditionBuilder: &mut string_builder::Builder,
    ) -> anyhow::Result<(), WeldsError> {
        conditionBuilder.append("(");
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
                    return Err(WeldsError::Other(anyhow::anyhow!(
                        "Filter function key is invalid: {:?}",
                        key.1
                    )))
                } // fire an error if the key is not recognized
            };

            let filterComplete = filterPart.format(&[&key.0]);
            if logical.is_none() {
                conditionBuilder.append(format!("{} {}", valueType, filterComplete));
            } else {
                conditionBuilder.append(format!(
                    " {} {} {}",
                    logical.unwrap().to_string().to_uppercase(),
                    valueType,
                    filterComplete
                ));
            }
        }
        conditionBuilder.append(")");

        Ok(())
    }

    fn buildSqlTableFilterQueryById(
        sqlBuilder: &mut string_builder::Builder,
        rootRules: &Vec<(String, ColumnFilter)>,
        filterConjunctions: Option<&Vec<String>>,
    ) -> anyhow::Result<bool, WeldsError> {
        let foundFilterRules = rootRules
            .iter()
            .filter(|x| {
                x.1.type_field
                    .eq(&PivotColumnType::Id.to_string().to_lowercase())
            })
            .collect::<Vec<_>>();

        if !foundFilterRules.is_empty() {
            if filterConjunctions.is_some()
                && ((rootRules.len() - 1) != filterConjunctions.as_ref().unwrap().len())
            {
                return Err(WeldsError::Other(anyhow::anyhow!(
                    "The number of filter conditions does not match the number of filter rules"
                )));
            }

            let fieldIds = foundFilterRules
                .iter()
                .map(|x| format!("'{}'", x.0))
                .collect::<Vec<_>>()
                .join(",");
            sqlBuilder.append(format!("AND fieldId IN ({})\n", fieldIds));

            if !foundFilterRules.is_empty() {
                sqlBuilder.append("\t\tAND (");
                let mut filterRuleIndex = 0;
                for (_, filter) in foundFilterRules.iter() {
                    let tableCode = filter.table.to_uppercase().parse::<FilterTableKey>();
                    let valueType = match tableCode {
                        Ok(FilterTableKey::STR) => TEXT_VALUE,
                        Ok(FilterTableKey::DATE) => DATETIME_VALUE,
                        Ok(FilterTableKey::BOOL) => BOOL_VALUE,
                        Ok(FilterTableKey::INTEGER) => NUMBER_VALUE,
                        Ok(FilterTableKey::FLOAT) => NUMBER_VALUE,
                        Ok(FilterTableKey::ENUM) => ENUM_VALUE,
                        // Ok(FilterTableKey::STR) => format!("{}.{}", VALUE_PREFIX, TEXT_VALUE),
                        // Ok(FilterTableKey::DATE) => format!("{}.{}", VALUE_PREFIX, DATETIME_VALUE),
                        // Ok(FilterTableKey::BOOL) => format!("{}.{}", VALUE_PREFIX, BOOL_VALUE),
                        // Ok(FilterTableKey::INTEGER) => format!("{}.{}", VALUE_PREFIX, NUMBER_VALUE),
                        // Ok(FilterTableKey::FLOAT) => format!("{}.{}", VALUE_PREFIX, NUMBER_VALUE),
                        // Ok(FilterTableKey::ENUM) => format!("{}.{}", VALUE_PREFIX, ENUM_VALUE),
                        _ => {
                            return Err(WeldsError::Other(anyhow::anyhow!(
                                "Filter table key is invalid: {:?}",
                                filter.table
                            )))
                        }
                    };

                    let mut conditionBuilder = string_builder::Builder::default();
                    buildFilterFunctionConditions(&valueType, &filter.rule, &mut conditionBuilder)?;

                    if 0 == filterRuleIndex {
                        sqlBuilder.append(format!(
                            "{}\n",
                            conditionBuilder.string().unwrap_or_default()
                        ));
                    } else {
                        sqlBuilder.append(format!(
                            "\t\tOR {}\n",
                            conditionBuilder.string().unwrap_or_default()
                        ));
                    }
                    filterRuleIndex += 1;
                }
                sqlBuilder.append(")");
            }
        }

        Ok(!foundFilterRules.is_empty())
    }

    fn buildSqlTableFilterQueryByName(
        sqlBuilder: &mut string_builder::Builder,
        rootRules: &Vec<(String, ColumnFilter)>,
        filterConjunctions: Option<&Vec<String>>,
    ) -> anyhow::Result<bool, WeldsError> {
        let foundFilterRules = rootRules
            .iter()
            .filter(|x| {
                x.1.type_field
                    .eq(&PivotColumnType::Name.to_string().to_lowercase())
            })
            .collect::<Vec<_>>();

        if !foundFilterRules.is_empty() {
            if filterConjunctions.is_some()
                && ((rootRules.len() - 1) != filterConjunctions.as_ref().unwrap().len())
            {
                return Err(WeldsError::Other(anyhow::anyhow!(
                    "The number of id filter conditions does not match the number of filter rules"
                )));
            }

            if !foundFilterRules.is_empty() {
                sqlBuilder.append("\t\tAND (");
                let mut filterRuleIndex = 0;
                for (column, filter) in foundFilterRules.iter() {
                    let valueType = format!("{}.{}", VALUE_PREFIX, column);
                    let mut conditionBuilder = string_builder::Builder::default();

                    buildFilterFunctionConditions(&valueType, &filter.rule, &mut conditionBuilder)?;

                    if 0 == filterRuleIndex {
                        sqlBuilder.append(format!(
                            "{}\n",
                            conditionBuilder.string().unwrap_or_default()
                        ));
                    } else {
                        sqlBuilder.append(format!(
                            "\t\tOR {}\n",
                            conditionBuilder.string().unwrap_or_default()
                        ));
                    }
                    filterRuleIndex += 1;
                }
                sqlBuilder.append(")");
            }
        }

        Ok(!foundFilterRules.is_empty())
    }

    pub(crate) fn buildSqlTableFilterQuery(
        sqlQuery: &mut String,
        runFilters: bool,
        filterQuery: Option<&FilterRoot>,
    ) -> anyhow::Result<String, WeldsError> {
        let mut filterConjunctions = None;
        let mut filterrules = None;

        if runFilters && filterQuery.is_some() {
            filterrules =
                getFilterruleQueryValueByColumn(filterQuery.unwrap(), &mut filterConjunctions);
        }

        if runFilters {
            if let Some(filterRoot) = filterQuery {
                let mut filterBuilder = string_builder::Builder::default();
                let mut hasBuildFilterrulesQuery = 0;
                if let Some(filterRules) = filterrules.as_ref() {
                    let mut sqlFilterPartForIds = string_builder::Builder::default();
                    let hasFilterById = buildSqlTableFilterQueryById(
                        &mut sqlFilterPartForIds,
                        &filterRules,
                        filterConjunctions.as_ref(),
                    )?;

                    hasBuildFilterrulesQuery += hasFilterById as usize;
                    if hasFilterById {
                        filterBuilder.append(sqlFilterPartForIds.string().unwrap_or_default());
                    }

                    let mut sqlFilterPartForCalumnNames = string_builder::Builder::default();
                    let hasFilterByName = buildSqlTableFilterQueryByName(
                        &mut sqlFilterPartForCalumnNames,
                        &filterRules,
                        filterConjunctions.as_ref(),
                    )?;

                    hasBuildFilterrulesQuery += hasFilterByName as usize;
                    if hasFilterByName {
                        filterBuilder
                            .append(sqlFilterPartForCalumnNames.string().unwrap_or_default());
                    }
                }

                if hasBuildFilterrulesQuery > 0 {
                    buildFilterQuerySequence(
                        sqlQuery,
                        VALUE_FILTER_KEY,
                        Some(&filterBuilder.string().unwrap_or_default()),
                    );
                } else {
                    buildFilterQuerySequence(sqlQuery, VALUE_FILTER_KEY, None);
                }

                let mut sortColumn: Option<ColumnSort> = None;
                let ref mut sortComplete = String::default();
                if let Some(sorting) = filterRoot.tablefilterquery.properties.sorting.as_ref() {
                    sortColumn = ColumnSort::build(
                        &sorting.type_field,
                        &format!("{}+{}", sorting.column, sorting.order),
                    );
                    if let Some(sort) = sortColumn.as_ref() {
                        let sortRule = match sort.rule {
                            SortRule::ASC => SORT_ASC_PART,
                            SortRule::DESC => SORT_DESC_PART,
                            _ => {
                                return Err(WeldsError::Other(anyhow::anyhow!(
                                    "Sort rule was invalid: is {}",
                                    sort.rule
                                )));
                            }
                        };
                        let sortDirection = sort.rule.to_string().to_uppercase();
                        *sortComplete = sortRule.format(&[sort.columnName.clone()]);
                        if sort
                            .type_field
                            .eq(&PivotColumnType::Id.to_string().to_lowercase())
                        {
                            *sortComplete = sortRule.format(&[SORT_VALUE_ORDER]);
                            let ref sortDeclaration =
                                getViewFilterPartQuery(QUERY_VIEWFILTERPART_SORTING).unwrap();

                            let mut vars: HashMap<String, String> = HashMap::new();
                            vars.insert(
                                "FIELDID".to_string(),
                                format!("'{}'", sort.columnName.clone()),
                            );
                            vars.insert("DIRECTION".to_string(), format!("'{}'", sortDirection));
                            let ref declaration =
                                strfmt(&sortDeclaration, &vars).unwrap_or_default();
                            buildFilterQuerySequence(
                                sqlQuery,
                                SORT_DECLERATIONS_KEY,
                                Some(declaration),
                            );
                            buildFilterQuerySequence(
                                sqlQuery,
                                SELECT_SORTING_VALUE_KEY,
                                Some(&format!(",{}", SORT_VALUE_ORDER)),
                            );
                            buildFilterQuerySequence(
                                sqlQuery,
                                SORT_JOINING_KEY,
                                Some(&SORT_JOINING_STATEMENT.format(&[VALUE_PREFIX, VALUE_PREFIX])),
                            );
                        } else {
                            buildFilterQuerySequence(sqlQuery, SELECT_SORTING_VALUE_KEY, None);
                            buildFilterQuerySequence(sqlQuery, SORT_DECLERATIONS_KEY, None);
                            buildFilterQuerySequence(sqlQuery, SORT_JOINING_KEY, None);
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
                        return Err(WeldsError::Other(anyhow::anyhow!(
                            "Start row must not less then 1 but is {}",
                            startrow
                        )));
                    }
                }

                if let Some(endrow) = filterRoot.tablefilterquery.properties.endrow.as_ref() {
                    if endrow.maximum >= startrow {
                        let fetchNext =
                            ENDROW_PART.format(&[&(endrow.maximum - startrow + 1).to_string()]);
                        rowLimitations.append(format!("\t\t{}\n", fetchNext));
                    } else {
                        return Err(WeldsError::Other(anyhow::anyhow!(
                            "End row must not less then startrow but is {}",
                            endrow.maximum
                        )));
                    }
                }

                if sortColumn.is_some() {
                    buildFilterQuerySequence(sqlQuery, ORDERING_KEY, Some(sortComplete));
                } else {
                    let ref orderBy = ORDER_BY_PART.format(&[DEFAULT_ORDER_STATEMENT]);
                    buildFilterQuerySequence(sqlQuery, SELECT_SORTING_VALUE_KEY, None);
                    buildFilterQuerySequence(sqlQuery, SORT_DECLERATIONS_KEY, None);
                    buildFilterQuerySequence(sqlQuery, SORT_JOINING_KEY, None);
                    buildFilterQuerySequence(sqlQuery, ORDERING_KEY, Some(orderBy));
                }

                buildFilterQuerySequence(
                    sqlQuery,
                    ROW_LIMITATION_KEY,
                    Some(&rowLimitations.string().unwrap_or_default()),
                );
            }
        }

        Ok(sqlQuery.clone())
    }
}
