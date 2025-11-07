//! MsSqlQueryFactory module provides functions to build and execute SQL queries for Microsoft SQL Server
//! based on dynamic filter and sort rules. It supports generating queries for filtering by ID and Name,
//! applying logical conjunctions, handling various data types, and managing pagination and sorting.
//!
//! # Functions
//!
//! - `buildQuerySequence`: Appends an SQL expression to a builder, optionally wrapping it in an envelope.
//! - `buildFilterFunctionConditions`: Constructs SQL filter conditions based on filter rules and logical conjunctions.
//! - `buildSqlTableFilterQueryById`: Builds SQL filter queries for columns of type ID, handling different data types and conjunctions.
//! - `buildSqlTableFilterQueryByName`: Builds SQL filter queries for columns of type Name, supporting logical conjunctions.
//! - `LoadData`: Asynchronously loads data from the database using a SQL query and parameters, returning a vector of loaded objects.
//! - `Execute`: Asynchronously executes a SQL command with parameters, returning the execution result.
//! - `buildSqlTableFilterQuery`: Main entry point to build a complete SQL query string with filtering, sorting, and pagination based on a filter query.
//!
//! # Errors
//!
//! Functions return `WeldsError` for invalid filter keys, mismatched conjunctions, and invalid sort or pagination parameters.
//!
//! # Usage
//!
//! Enable the `db_mssql` feature to use this module. Integrate with the rest of the database abstraction layer to dynamically build and execute queries for Microsoft SQL Server.
#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlQueryFactory {
    use crate::Database::{
        Filter::{
            FilterQuery::FilterRoot,
            SqlScripts::{
                getViewFilterPartQuery, DECLARE_FILTERED_PATIENT_IDLIST,
                FILTERED_PATIENT_ID_LIST_BOOLEAN_TABLE, FILTERED_PATIENT_ID_LIST_DATE_TABLE,
                FILTERED_PATIENT_ID_LIST_ENUM_TABLE, FILTERED_PATIENT_ID_LIST_NUMBER_TABLE,
                FILTERED_PATIENT_ID_LIST_TEXT_TABLE, QUERY_VIEWFILTERPART_BOOLEANVALUES,
                QUERY_VIEWFILTERPART_DATEVALUES, QUERY_VIEWFILTERPART_ENUMVALUES,
                QUERY_VIEWFILTERPART_MAIN, QUERY_VIEWFILTERPART_NUMBERVALUES,
                QUERY_VIEWFILTERPART_SORTING, QUERY_VIEWFILTERPART_TEXTVALUES,
                VALUEENUMERATION_VALUE, VALUEIDLIST_DATE_VALUE, VALUEIDLIST_VALUE,
            },
        },
        FilterFunctionKey, FilterTableKey, LogicalConjunctionKey,
        MsSql::{
            ENDROW_PART, FILTER_BLANK_PART, FILTER_CONTAINS_PART, FILTER_ENDSWITH_PART,
            FILTER_EQUALS_PART, FILTER_GREATER_OR_EQUAL_PART, FILTER_GREATER_PART,
            FILTER_LESS_OR_EQUAL_PART, FILTER_LESS_PART, FILTER_NOTBLANK_PART,
            FILTER_NOTCONTAINS_PART, FILTER_NOTEQUAL_PART, FILTER_STARTSWITH_PART, ORDER_BY_PART,
            SORT_ASC_PART, SORT_DESC_PART, STARTROW_PART, VIEW_FIELD_ID_PART, VIEW_FORM_VALUE_PART,
            VIEW_FORM_WHERECLAUSE_PART,
        },
        MsSqlWorker::{getFilterruleQueryValueByColumn, ColumnFilter, ColumnSort},
        PivotColumnType, SortRule, WHERE,
    };
    use dyn_fmt::AsStrFormatExt;
    use std::collections::HashMap;
    use strfmt::strfmt;
    use welds::{state::DbState, Client, Row, WeldsError};
    use welds_connections::ExecuteResult;

    const WHERE_COMMAND: &'static str = "where_command";
    const FILTERED_WHERE_CLAUSE: &'static str = "filteredwhereclause";
    const FILTERED_TABLE_CONDITIONS: &'static str = "filtered_table_conditions";

    const SORT_JOINING: &'static str = "sort_joining";
    const SORTED_JOINED_VALUE: &'static str = "sorted_joined_value";
    const SORTED_VALUE_STATEMENT: &'static str = ",sortedvalues.value AS value";

    fn setSortingPlaceholder(
        source: &str,
        vars: &mut HashMap<String, String>,
        value: &str,
        sql: &str,
    ) -> String {
        vars.insert(SORTED_JOINED_VALUE.to_string(), value.to_string());
        vars.insert(SORT_JOINING.to_string(), sql.to_string());
        strfmt(source, &vars).unwrap()
    }

    fn setSkippedSelfSorting(source: &str, vars: &mut HashMap<String, String>) -> String {
        setSortingPlaceholder(
            source,
            vars,
            &format!("{{{}}}", SORTED_JOINED_VALUE),
            &format!("{{{}}}", SORT_JOINING),
        )
    }

    fn buildQuerySequence(
        sqlBuilder: &mut string_builder::Builder,
        expressionEnvelope: Option<&String>,
        sqlExpression: &str,
        sqlExtension: &str,
    ) {
        if expressionEnvelope.is_some() {
            let mut vars: HashMap<String, String> = HashMap::new();
            vars.insert(
                "select_with_table_part".to_string(),
                sqlExpression.to_string(),
            );
            vars.insert(
                "select_extension_table_part".to_string(),
                sqlExtension.to_string(),
            );
            let envelope = strfmt(expressionEnvelope.as_ref().unwrap(), &vars).unwrap();
            sqlBuilder.append(envelope);
        } else {
            sqlBuilder.append(format!("{}\n{}", sqlExpression, sqlExtension));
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
                Some(FilterFunctionKey::LESSTHAN) => FILTER_LESS_PART,
                Some(FilterFunctionKey::LESSTHANOREQUAL) => FILTER_LESS_OR_EQUAL_PART,
                Some(FilterFunctionKey::GREATERTHAN) => FILTER_GREATER_PART,
                Some(FilterFunctionKey::GREATERTHANOREQUAL) => FILTER_GREATER_OR_EQUAL_PART,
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
        sqlFormValueWhereClause: &mut string_builder::Builder,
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

            let mut sqlDeclerations = string_builder::Builder::default();
            let mut sqlFieldIds = string_builder::Builder::default();
            let mut sqlFormValueSubQueries = string_builder::Builder::default();

            let mut filteredTableDecleration;
            let mut viewFilterMainPart = getViewFilterPartQuery(QUERY_VIEWFILTERPART_MAIN).unwrap();

            for (column, filter) in foundFilterRules.iter() {
                let formlistValue;
                let mut filterConjunction = "AND";
                if filterConjunctions.is_some() {
                    filterConjunction = filterConjunctions
                        .as_ref()
                        .unwrap()
                        .iter()
                        .nth(filter.index - 1)
                        .unwrap();
                }

                let tableCode = filter.table.to_uppercase().parse::<FilterTableKey>();
                let subquery = match tableCode {
                    Ok(FilterTableKey::STR) => {
                        filteredTableDecleration =
                            FILTERED_PATIENT_ID_LIST_TEXT_TABLE.format(&[index]);
                        sqlDeclerations.append(format!(
                            "{}\n",
                            DECLARE_FILTERED_PATIENT_IDLIST.format(&[&filteredTableDecleration])
                        ));
                        formlistValue = VALUEIDLIST_VALUE.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_TEXTVALUES).unwrap()
                    }
                    Ok(FilterTableKey::DATE) => {
                        filteredTableDecleration =
                            FILTERED_PATIENT_ID_LIST_DATE_TABLE.format(&[index]);
                        sqlDeclerations.append(format!(
                            "{}\n",
                            DECLARE_FILTERED_PATIENT_IDLIST.format(&[&filteredTableDecleration])
                        ));
                        formlistValue = VALUEIDLIST_DATE_VALUE.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_DATEVALUES).unwrap()
                    }
                    Ok(FilterTableKey::BOOL) => {
                        filteredTableDecleration =
                            FILTERED_PATIENT_ID_LIST_BOOLEAN_TABLE.format(&[index]);
                        sqlDeclerations.append(format!(
                            "{}\n",
                            DECLARE_FILTERED_PATIENT_IDLIST.format(&[&filteredTableDecleration])
                        ));
                        formlistValue = VALUEIDLIST_VALUE.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_BOOLEANVALUES).unwrap()
                    }
                    Ok(FilterTableKey::FLOAT) => {
                        filteredTableDecleration =
                            FILTERED_PATIENT_ID_LIST_NUMBER_TABLE.format(&[index]);
                        sqlDeclerations.append(format!(
                            "{}\n",
                            DECLARE_FILTERED_PATIENT_IDLIST.format(&[&filteredTableDecleration])
                        ));
                        formlistValue = VALUEIDLIST_VALUE.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_NUMBERVALUES).unwrap()
                    }
                    Ok(FilterTableKey::ENUM) => {
                        filteredTableDecleration =
                            FILTERED_PATIENT_ID_LIST_ENUM_TABLE.format(&[index]);
                        sqlDeclerations.append(format!(
                            "{}\n",
                            DECLARE_FILTERED_PATIENT_IDLIST.format(&[&filteredTableDecleration])
                        ));
                        formlistValue = VALUEENUMERATION_VALUE.to_string();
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
                    sqlFieldIds.append(format!("({})", VIEW_FIELD_ID_PART.format(&[column])));
                    sqlFormValueWhereClause
                        .append(VIEW_FORM_WHERECLAUSE_PART.format(&[&filteredTableDecleration]));
                } else {
                    sqlFieldIds.append(format!(
                        "\n\t\t\tOR ({})",
                        VIEW_FIELD_ID_PART.format(&[&column])
                    ));
                    sqlFormValueWhereClause.append(format!(
                        "\nAND {}",
                        VIEW_FORM_WHERECLAUSE_PART.format(&[&filteredTableDecleration])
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
                    "filteredPatientIdList".to_string(),
                    filteredTableDecleration,
                );
                vars.insert("conjunction".to_string(), filterConjunction.to_string());
                vars.insert("datafilter".to_string(), addExpression);
                let formValueQuery = strfmt(&subquery, &vars).unwrap();
                sqlFormValueSubQueries.append(format!("\n{}", formValueQuery));

                index += 1;
            }

            let mut vars: HashMap<String, String> = HashMap::new();
            vars.insert(
                "declarations".to_string(),
                sqlDeclerations.string().unwrap(),
            );
            vars.insert(
                "field_ids".to_string(),
                format!("({})", sqlFieldIds.string().unwrap()),
            );
            vars.insert(
                "filteredPatientIdLists".to_string(),
                sqlFormValueSubQueries.string().unwrap(),
            );

            viewFilterMainPart = strfmt(&viewFilterMainPart, &vars).unwrap();
            sqlBuilder.append(viewFilterMainPart);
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

            sqlBuilder.append("AND (");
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
                    sqlBuilder.append(format!(")\n\t{} (", filterConjunction));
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
        sqlExtension: &str,
        sortJoinigQuery: &str,
        filterQuery: Option<&FilterRoot>,
    ) -> anyhow::Result<String, WeldsError> {
        let mut sortColumnId = None;
        let mut builder = string_builder::Builder::default();

        if filterQuery.is_none() {
            let sqlExpression = sqlSelectionHeader.to_string();
            let mut vars: HashMap<String, String> = HashMap::new();
            vars.insert(WHERE_COMMAND.to_string(), String::default());
            vars.insert(FILTERED_WHERE_CLAUSE.to_string(), String::default());
            let substSqlExtension = strfmt(&sqlExtension, &vars).unwrap();

            let mut tmpBuilder = string_builder::Builder::default();
            buildQuerySequence(
                &mut tmpBuilder,
                expressionEnvelope,
                &sqlExpression,
                &substSqlExtension,
            );

            let mut vars: HashMap<String, String> = HashMap::new();
            vars.insert(FILTERED_TABLE_CONDITIONS.to_string(), String::default());
            builder.append(setSkippedSelfSorting(
                &tmpBuilder.string().unwrap(),
                &mut vars,
            ));
        }

        if let Some(filterRoot) = filterQuery {
            let mut filterConjunctions = None;
            let filterRules = getFilterruleQueryValueByColumn(filterRoot, &mut filterConjunctions);
            if let Some(filterRules) = filterRules {
                let mut sqlFormValueWhereClause = string_builder::Builder::default();
                let hasFilterById = buildSqlTableFilterQueryById(
                    &mut builder,
                    &filterRules,
                    filterConjunctions.as_ref(),
                    &mut sqlFormValueWhereClause,
                )?;
                if expressionEnvelope.is_some() {
                    // is for row counting
                    let mut tmpBuilder = string_builder::Builder::default();
                    buildSqlTableFilterQueryByName(
                        &mut tmpBuilder,
                        &filterRules,
                        filterConjunctions.as_ref(),
                    )?;

                    let mut vars: HashMap<String, String> = HashMap::new();
                    vars.insert(
                        FILTERED_TABLE_CONDITIONS.to_string(),
                        tmpBuilder.string().unwrap_or_default(),
                    );

                    let sqlExpression = setSkippedSelfSorting(&sqlSelectionHeader, &mut vars);
                    let mut substSqlExtension = sqlExtension.to_string();

                    let mut filteredvars: HashMap<String, String> = HashMap::new();

                    let mut whereClause = String::default();
                    if hasFilterById {
                        whereClause = sqlFormValueWhereClause.string().unwrap_or_default();
                        if !whereClause.is_empty() {
                            whereClause = format!("AND {}", whereClause);
                        }
                    }

                    filteredvars.insert(FILTERED_WHERE_CLAUSE.to_string(), whereClause);
                    if substSqlExtension.find(WHERE_COMMAND).is_some() {
                        if hasFilterById {
                            filteredvars.insert(WHERE_COMMAND.to_string(), WHERE.to_string());
                        } else {
                            filteredvars.insert(WHERE_COMMAND.to_string(), String::default());
                        }
                    }

                    substSqlExtension = strfmt(&sqlExtension, &filteredvars).unwrap();
                    buildQuerySequence(
                        &mut builder,
                        expressionEnvelope,
                        &sqlExpression,
                        &substSqlExtension,
                    );
                } else {
                    let mut tmpBuilder = string_builder::Builder::default();
                    buildSqlTableFilterQueryByName(
                        &mut tmpBuilder,
                        &filterRules,
                        filterConjunctions.as_ref(),
                    )?;

                    let mut vars: HashMap<String, String> = HashMap::new();
                    vars.insert(
                        FILTERED_TABLE_CONDITIONS.to_string(),
                        tmpBuilder.string().unwrap_or_default(),
                    );

                    let sqlExpression = setSkippedSelfSorting(&sqlSelectionHeader, &mut vars);
                    let mut substSqlExtension = sqlExtension.to_string();

                    let mut filteredvars: HashMap<String, String> = HashMap::new();

                    let mut whereClause = String::default();
                    if hasFilterById {
                        whereClause = sqlFormValueWhereClause.string().unwrap_or_default();
                        if !whereClause.is_empty() {
                            whereClause = format!("AND {}", whereClause);
                        }
                    }
                    filteredvars.insert(FILTERED_WHERE_CLAUSE.to_string(), whereClause);

                    if substSqlExtension.find(WHERE_COMMAND).is_some() {
                        if hasFilterById {
                            filteredvars.insert(WHERE_COMMAND.to_string(), WHERE.to_string());
                        } else {
                            filteredvars.insert(WHERE_COMMAND.to_string(), String::default());
                        }
                    }

                    substSqlExtension = strfmt(&sqlExtension, &filteredvars).unwrap();
                    buildQuerySequence(
                        &mut builder,
                        expressionEnvelope,
                        &sqlExpression,
                        &substSqlExtension,
                    );
                }
            } else {
                let sqlExpression = sqlSelectionHeader.to_string();
                let mut vars: HashMap<String, String> = HashMap::new();
                vars.insert(WHERE_COMMAND.to_string(), String::default());
                vars.insert(FILTERED_WHERE_CLAUSE.to_string(), String::default());
                let substSqlExtension = strfmt(&sqlExtension, &vars).unwrap();

                let mut tmpBuilder = string_builder::Builder::default();
                buildQuerySequence(
                    &mut tmpBuilder,
                    expressionEnvelope,
                    &sqlExpression,
                    &substSqlExtension,
                );

                let mut vars: HashMap<String, String> = HashMap::new();
                vars.insert(FILTERED_TABLE_CONDITIONS.to_string(), String::default());
                builder.append(setSkippedSelfSorting(
                    &tmpBuilder.string().unwrap(),
                    &mut vars,
                ));
            }

            if expressionEnvelope.is_none() {
                // only for data selection
                // handle sorting and pagination
                let mut sortColumn: Option<ColumnSort> = None;
                if let Some(sorting) = filterRoot.tablefilterquery.properties.sorting.as_ref() {
                    sortColumn = ColumnSort::build(
                        &sorting.type_field,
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

                    let mut sortComplete = sortRule.format(&[sort.columnName.clone()]);
                    if sort
                        .type_field
                        .eq(&PivotColumnType::Id.to_string().to_lowercase())
                    {
                        sortColumnId = Some(sort.columnName.clone());
                        sortComplete = sortRule.format(&["value"]);
                    }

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

        let mut builderString = builder.string().unwrap();

        if let Some(sortfieldId) = sortColumnId {
            let mut viewFilterSortingPart =
                getViewFilterPartQuery(QUERY_VIEWFILTERPART_SORTING).unwrap();
            let mut vars: HashMap<String, String> = HashMap::new();
            vars.insert("FIELDID".to_string(), format!("'{}'", sortfieldId));
            viewFilterSortingPart = strfmt(&viewFilterSortingPart, &vars).unwrap();
            builderString = viewFilterSortingPart + "\n" + &builderString;

            vars = HashMap::new();
            builderString = setSortingPlaceholder(
                &builderString,
                &mut vars,
                SORTED_VALUE_STATEMENT,
                sortJoinigQuery,
            );
        } else {
            let mut vars: HashMap<String, String> = HashMap::new();
            builderString = setSortingPlaceholder(
                &builderString,
                &mut vars,
                &String::default(),
                &String::default(),
            );
        }

        Ok(builderString)
    }
}
