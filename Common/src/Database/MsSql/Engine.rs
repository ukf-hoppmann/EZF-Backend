//! MsSqlQueryFactory module provides functions for building and executing SQL queries for Microsoft SQL Server
//! with advanced filtering, sorting, and pagination capabilities. It is enabled with the "db_mssql" feature.
//!
//! # Functions
//!
//! - `buildQuerySequence`: Appends a SQL expression to a builder, optionally wrapping it in an envelope.
//! - `buildSqlTableFilterQueryById`: Builds SQL filter queries for columns of type "Id" using filter rules.
//! - `buildSqlTableFilterQueryByName`: Builds SQL filter queries for columns of type "Name" using filter rules.
//! - `LoadData`: Asynchronously loads data from the database and maps rows to domain objects.
//! - `Execute`: Asynchronously executes a SQL statement and returns the result.
//! - `buildSqlTableFilterQuery`: Constructs a complete SQL query string with filtering, sorting, and pagination.
//!
//! # Usage
//!
//! This module is intended for internal use in the database engine, supporting dynamic query generation
//! for complex filtering scenarios, including embedded filters and logical operations.
//!
//! # Errors
//!
//! Functions return `WeldsError` for invalid filter keys, table keys, or query parameters.
//!
//! # Dependencies
//!
//! Relies on external crates: `dyn_fmt`, `strfmt`, `welds`, `welds_connections`, and `string_builder`.
#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlQueryFactory {
    use crate::Database::{
        Filter::{
            FilterQuery::FilterRoot,
            SqlScripts::{
                getViewFilterPartQuery, QUERY_VIEWFILTERPART_BOOLEANVALUES,
                QUERY_VIEWFILTERPART_DATEVALUES, QUERY_VIEWFILTERPART_EMBEDDED,
                QUERY_VIEWFILTERPART_ENUMVALUES, QUERY_VIEWFILTERPART_MAIN,
                QUERY_VIEWFILTERPART_NUMBERVALUES, QUERY_VIEWFILTERPART_TEXTVALUES,
                TMP_TABLE_FOR_VALUEIDLIST_BOOL, TMP_TABLE_FOR_VALUEIDLIST_DATE,
                TMP_TABLE_FOR_VALUEIDLIST_ENUM, TMP_TABLE_FOR_VALUEIDLIST_NUMBER,
                TMP_TABLE_FOR_VALUEIDLIST_TEXT, VALUEENUMERATION_VALUE, VALUEIDLIST_DATE_VALUE,
                VALUEIDLIST_VALUE,
            },
        },
        FilterFunctionKey, FilterTableKey, LogicalConjunctionKey,
        MsSql::{
            ENDROW_PART, FILTER_AFTER_PART, FILTER_BEFORE_PART, FILTER_BLANK_PART,
            FILTER_CONTAINS_PART, FILTER_ENDSWITH_PART, FILTER_EQUALS_PART, FILTER_NOTBLANK_PART,
            FILTER_NOTCONTAINS_PART, FILTER_NOTEQUAL_PART, FILTER_STARTSWITH_PART, ORDER_BY_PART,
            SORT_ASC_PART, SORT_DESC_PART, STARTROW_PART, VIEW_FIELD_NAME_PART,
            VIEW_FORM_VALUE_PART, VIEW_FORM_WHERECLAUSE_PART,
        },
        MsSqlWorker::{getFilterruleQueryValueByColumn, ColumnFilter, ColumnSort},
        PivotColumnType, SortAction, SortRule,
    };
    use dyn_fmt::AsStrFormatExt;
    use std::collections::HashMap;
    use strfmt::strfmt;
    use welds::{state::DbState, Client, Row, WeldsError};
    use welds_connections::ExecuteResult;

    fn buildQuerySequence(
        sqlBuilder: &mut string_builder::Builder,
        expressionEnvelope: Option<&String>,
        sqlExpression: &str,
    ) {
        if expressionEnvelope.is_some() {
            let mut vars: HashMap<String, String> = HashMap::new();
            vars.insert("sqlExpression".to_string(), sqlExpression.to_string());
            let envelope = strfmt(&expressionEnvelope.unwrap().clone(), &vars).unwrap();
            sqlBuilder.append(envelope);
        } else {
            sqlBuilder.append(sqlExpression);
        }
    }

    fn buildFilterFunctionConditions(
        filterRun: &mut i32,
        column: &str,
        formlistValue: &str,
        filterrules: &Vec<(
            (String, Option<FilterFunctionKey>),
            Option<LogicalConjunctionKey>,
        )>,
        conditionBuilder: &mut string_builder::Builder,
    ) -> anyhow::Result<(), WeldsError> {
        for (key, logical) in filterrules.iter() {
            let filterPart = match key.1 {
                Some(FilterFunctionKey::CONTAINS) => FILTER_CONTAINS_PART,
                Some(FilterFunctionKey::NOTCONTAINS) => FILTER_NOTCONTAINS_PART,
                Some(FilterFunctionKey::EQUALS) => FILTER_EQUALS_PART,
                Some(FilterFunctionKey::NOTEQUAL) => FILTER_NOTEQUAL_PART,
                Some(FilterFunctionKey::STARTSWITH) => FILTER_STARTSWITH_PART,
                Some(FilterFunctionKey::ENDSWITH) => FILTER_ENDSWITH_PART,
                Some(FilterFunctionKey::BEFORE) => FILTER_BEFORE_PART,
                Some(FilterFunctionKey::AFTER) => FILTER_AFTER_PART,
                Some(FilterFunctionKey::BLANK) => &FILTER_BLANK_PART.format(&[column]),
                Some(FilterFunctionKey::NOTBLANK) => &FILTER_NOTBLANK_PART.format(&[column]),
                _ => {
                    return Err(WeldsError::Other(anyhow::anyhow!(
                        "Filter function key is invalid: {:?}",
                        key.1
                    )))
                } // fire an error if the key is not recognized
            };

            let filterComplete = filterPart.format(&[&key.0]);
            if 0 == *filterRun {
                *filterRun += 1;
                conditionBuilder.append(format!("({} {})", formlistValue, filterComplete));
            } else {
                if logical.is_none() {
                    conditionBuilder.append(format!("({} {})", formlistValue, filterComplete));
                } else {
                    conditionBuilder.append(format!(
                        " {} ({} {})",
                        logical.unwrap().to_string().to_uppercase(),
                        formlistValue,
                        filterComplete
                    ));
                }
            }
        }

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
            let mut index = 0;

            if filterConjunctions.is_some()
                && ((rootRules.len() - 1) != filterConjunctions.as_ref().unwrap().len())
            {
                return Err(WeldsError::Other(anyhow::anyhow!(
                    "The number of filter conditions does not match the number of filter rules"
                )));
            }

            let mut sqlFieldNames = string_builder::Builder::default();
            let mut sqlFormValueSubQueries = string_builder::Builder::default();
            let mut sqlFormValueWhereClauseQuery = string_builder::Builder::default();

            let mut viewFilterMainPart = getViewFilterPartQuery(QUERY_VIEWFILTERPART_MAIN).unwrap();

            for (column, filter) in foundFilterRules.iter() {
                let formlistValue;
                let formlistValueIdListType;

                let mut filterConjunction = "OR";
                if filterConjunctions.is_some() {
                    filterConjunction = match filterConjunctions
                        .as_ref()
                        .unwrap()
                        .iter()
                        .nth(filter.index - 1)
                        .unwrap()
                        .to_uppercase()
                        .as_str()
                    {
                        "AND" => "OR",
                        "OR" => "AND",
                        _ => {
                            return Err(WeldsError::Other(anyhow::anyhow!(
                                "Logical conjunction is invalid: is {}",
                                filterConjunction
                            )))
                        }
                    };
                }

                let tableCode = filter.table.to_uppercase().parse::<FilterTableKey>();
                let mut subquery = match tableCode {
                    Ok(FilterTableKey::STR) => {
                        formlistValue = VALUEIDLIST_VALUE.to_string();
                        formlistValueIdListType = TMP_TABLE_FOR_VALUEIDLIST_TEXT.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_TEXTVALUES).unwrap()
                    }
                    Ok(FilterTableKey::DATE) => {
                        formlistValue = VALUEIDLIST_DATE_VALUE.to_string();
                        formlistValueIdListType = TMP_TABLE_FOR_VALUEIDLIST_DATE.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_DATEVALUES).unwrap()
                    }
                    Ok(FilterTableKey::BOOL) => {
                        formlistValue = VALUEIDLIST_VALUE.to_string();
                        formlistValueIdListType = TMP_TABLE_FOR_VALUEIDLIST_BOOL.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_BOOLEANVALUES).unwrap()
                    }
                    Ok(FilterTableKey::FLOAT) => {
                        formlistValue = VALUEIDLIST_VALUE.to_string();
                        formlistValueIdListType = TMP_TABLE_FOR_VALUEIDLIST_NUMBER.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_NUMBERVALUES).unwrap()
                    }
                    Ok(FilterTableKey::ENUM) => {
                        formlistValue = VALUEENUMERATION_VALUE.to_string();
                        formlistValueIdListType = TMP_TABLE_FOR_VALUEIDLIST_ENUM.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_ENUMVALUES).unwrap()
                    }
                    _ => {
                        return Err(WeldsError::Other(anyhow::anyhow!(
                            "Filter table key is invalid: {:?}",
                            filter.table
                        )))
                    }
                };

                if 0 == index {
                    sqlFieldNames.append(format!("({})", VIEW_FIELD_NAME_PART.format(&[column])));
                    sqlFormValueWhereClauseQuery
                        .append(VIEW_FORM_WHERECLAUSE_PART.format(&[&formlistValueIdListType]));
                } else {
                    sqlFieldNames.append(format!(
                        "\n\t\t\tOR ({})",
                        VIEW_FIELD_NAME_PART.format(&[&column])
                    ));
                    sqlFormValueWhereClauseQuery.append(format!(
                        "\n\t\tAND {}",
                        VIEW_FORM_WHERECLAUSE_PART.format(&[&formlistValueIdListType])
                    ));
                }

                let mut conditionBuilder = string_builder::Builder::default();
                let mut filterRun = 0;

                buildFilterFunctionConditions(
                    &mut filterRun,
                    column,
                    &formlistValue,
                    &filter.rule,
                    &mut conditionBuilder,
                )?;

                let addExpression =
                    VIEW_FORM_VALUE_PART.format(&[column, &conditionBuilder.string().unwrap()]);

                let mut vars: HashMap<String, String> = HashMap::new();
                vars.insert(
                    "formvalueidlisttype".to_string(),
                    formlistValueIdListType.clone(),
                );
                vars.insert(
                    "datatype".to_string(),
                    format!("'{}'", filter.table.to_lowercase()),
                );
                vars.insert("conjunction".to_string(), filterConjunction.to_string());
                vars.insert("datafilter".to_string(), addExpression);
                subquery = strfmt(&subquery, &vars).unwrap();
                sqlFormValueSubQueries.append(format!(",\n{}", subquery));

                index += 1;
            }

            let mut vars: HashMap<String, String> = HashMap::new();
            vars.insert(
                "field_names".to_string(),
                format!("({})", sqlFieldNames.string().unwrap()),
            );
            vars.insert(
                "formvalue_subqueries".to_string(),
                sqlFormValueSubQueries.string().unwrap(),
            );
            vars.insert(
                "formvalues_whereclause".to_string(),
                format!("({})", sqlFormValueWhereClauseQuery.string().unwrap()),
            );

            viewFilterMainPart = strfmt(&viewFilterMainPart, &vars).unwrap();
            sqlBuilder.append(format!("{}\n", viewFilterMainPart));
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
            let mut filterRun = 0;
            let mut prevColumn: Option<String> = None;

            if filterConjunctions.is_some()
                && ((rootRules.len() - 1) != filterConjunctions.as_ref().unwrap().len())
            {
                return Err(WeldsError::Other(anyhow::anyhow!(
                    "The number of filter conditions does not match the number of filter rules"
                )));
            }

            sqlBuilder.append("\nAND (");
            for (column, filter) in foundFilterRules.iter() {
                if prevColumn.is_some() && !prevColumn.as_ref().unwrap().eq(column) {
                    let mut filterConjunction = "AND";
                    if filterConjunctions.is_some() {
                        filterConjunction = filterConjunctions
                            .as_ref()
                            .unwrap()
                            .iter()
                            .nth(filter.index - 1)
                            .unwrap();
                    }
                    sqlBuilder.append(format!(")\n{} (", filterConjunction));
                }

                let formListValue = column.to_string();
                buildFilterFunctionConditions(
                    &mut filterRun,
                    column,
                    &formListValue,
                    &filter.rule,
                    sqlBuilder,
                )?;

                prevColumn = Some(column.to_string());
            }
            sqlBuilder.append(")");
        }

        Ok(!foundFilterRules.is_empty())
    }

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
        expressionEnvelope: Option<&String>,
        sqlSelectionHeader: &str,
        filterQuery: Option<&FilterRoot>,
    ) -> anyhow::Result<String, WeldsError> {
        let mut builder = string_builder::Builder::default();

        if filterQuery.is_none() {
            buildQuerySequence(&mut builder, expressionEnvelope, sqlSelectionHeader);
        }

        if let Some(filterRoot) = filterQuery {
            let mut filterConjunctions = None;
            let filterRules = getFilterruleQueryValueByColumn(filterRoot, &mut filterConjunctions);
            if let Some(filterRules) = filterRules {
                let hasFilterById = buildSqlTableFilterQueryById(
                    &mut builder,
                    &filterRules,
                    filterConjunctions.as_ref(),
                )?;
                if expressionEnvelope.is_some() {
                    // is for row counting
                    let mut tmpBuilder = string_builder::Builder::default();
                    tmpBuilder.append(sqlSelectionHeader);
                    buildSqlTableFilterQueryByName(
                        &mut tmpBuilder,
                        &filterRules,
                        filterConjunctions.as_ref(),
                    )?;

                    if hasFilterById {
                        let embeddedPart =
                            getViewFilterPartQuery(QUERY_VIEWFILTERPART_EMBEDDED).unwrap();
                        tmpBuilder.append(format!("\nAND ({})", embeddedPart));
                    }

                    buildQuerySequence(
                        &mut builder,
                        expressionEnvelope,
                        &tmpBuilder.string().unwrap(),
                    );
                } else {
                    builder.append(sqlSelectionHeader);
                    buildSqlTableFilterQueryByName(
                        &mut builder,
                        &filterRules,
                        filterConjunctions.as_ref(),
                    )?;

                    if hasFilterById {
                        let embeddedPart =
                            getViewFilterPartQuery(QUERY_VIEWFILTERPART_EMBEDDED).unwrap();
                        builder.append(format!("\nAND ({})", embeddedPart));
                    }
                }
            }

            if expressionEnvelope.is_none() {
                // only for data selection
                // handle sorting and pagination
                let mut sortColumn: Option<ColumnSort> = None;
                if let Some(sorting) = filterRoot.tablefilterquery.properties.sorting.as_ref() {
                    sortColumn = ColumnSort::build(
                        sorting.sortaction.parse::<SortAction>().unwrap_or_default(),
                        &format!("{}+{}", sorting.column, sorting.order),
                    );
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
                if let Some(start) = filterRoot.tablefilterquery.properties.startrow.as_ref() {
                    startrow = start.minimum;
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

                if let Some(endrow) = filterRoot.tablefilterquery.properties.endrow.as_ref() {
                    if endrow.maximum >= startrow {
                        let fetchNext =
                            ENDROW_PART.format(&[&(endrow.maximum - startrow + 1).to_string()]);
                        builder.append(format!("\n{}", fetchNext));
                    } else {
                        return Err(WeldsError::Other(anyhow::anyhow!(
                            "End row must not less then startrow but is {}",
                            endrow.maximum
                        )));
                    }
                }
            }
        }

        Ok(builder.string().unwrap())
    }
}
