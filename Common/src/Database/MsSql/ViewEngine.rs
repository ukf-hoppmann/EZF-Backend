//! MsSqlQueryFactory module provides functions for building and executing SQL queries
//! specifically tailored for Microsoft SQL Server (MsSql) backends. It includes utilities
//! for constructing dynamic filter and sorting clauses, handling different data types,
//! and supporting pagination and sorting for tabular data queries.
//!
//! # Features
//! - Dynamic SQL query generation for filtering and sorting
//! - Support for various filter types (Id, Name, Date, Enum, etc.)
//! - Pagination and sorting logic
//! - Integration with the `welds` ORM and connection traits
//! - Error handling with `anyhow` and `WeldsError`
//!
//! # Main Functions
//! - `LoadData`: Asynchronously loads data from the database using a generated SQL query.
//! - `Execute`: Executes a SQL command asynchronously.
//! - `buildSqlTableFilterQuery`: Constructs a SQL query string with dynamic filters, sorting, and pagination.
//!
//! # Internal Utilities
//! - `buildFilterFunctionConditions`: Builds SQL filter conditions for a given column and filter rules.
//! - `buildSqlTableFilterQueryById`: Builds filter queries for columns of type Id.
//! - `buildSqlTableFilterQueryByName`: Builds filter queries for columns of type Name.
//! - Helper functions for formatting and assembling SQL fragments.
//!
//! # Usage
//! This module is intended for internal use within the database abstraction layer and is
//! enabled only when the `db_mssql` feature is active.
#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlQueryFactory {
    use crate::Database::{
        Filter::{
            FilterQuery::FilterRoot,
            SqlScripts::{
                getViewFilterPartQuery, DECLARE_FILTERED_PATIENT_IDLIST,
                FILTERED_PATIENT_ID_LIST_BOOLEAN_TABLE, FILTERED_PATIENT_ID_LIST_DATE_TABLE,
                FILTERED_PATIENT_ID_LIST_ENUM_TABLE, FILTERED_PATIENT_ID_LIST_FLOAT_TABLE,
                FILTERED_PATIENT_ID_LIST_INTEGER_TABLE, FILTERED_PATIENT_ID_LIST_TEXT_TABLE,
                QUERY_VIEWFILTERPART_BOOLEANVALUES, QUERY_VIEWFILTERPART_DATEVALUES,
                QUERY_VIEWFILTERPART_ENUMVALUES, QUERY_VIEWFILTERPART_FLOATVALUES,
                QUERY_VIEWFILTERPART_INTEGERVALUES, QUERY_VIEWFILTERPART_MAIN,
                QUERY_VIEWFILTERPART_SORTING, QUERY_VIEWFILTERPART_TEXTVALUES,
                VALUEENUMERATION_VALUE, VALUEIDLIST_DATE_VALUE, VALUEIDLIST_VALUE,
            },
        },
        FilterFunctionKey, FilterTableKey, LogicalConjunctionKey,
        MsSql::{
            ENDROW_PART, FILTER_CONTAINS_PART, FILTER_ENDSWITH_PART, FILTER_EQUALS_PART,
            FILTER_GREATER_OR_EQUAL_PART, FILTER_GREATER_PART, FILTER_LESS_OR_EQUAL_PART,
            FILTER_LESS_PART, FILTER_NOTBLANK_PART, FILTER_NOTCONTAINS_PART, FILTER_NOTEQUAL_PART,
            FILTER_STARTSWITH_PART, ORDER_BY_PART, SORT_ASC_PART, SORT_DESC_PART, STARTROW_PART,
            VIEW_FIELD_ID_PART, VIEW_FORM_VALUE_PART, VIEW_FORM_WHERECLAUSE_PART1,
            VIEW_FORM_WHERECLAUSE_PART2,
        },
        MsSqlWorker::{getFilterruleQueryValueByColumn, ColumnFilter, ColumnSort},
        PivotColumnType, SortRule, WHERE,
    };
    use dyn_fmt::AsStrFormatExt;
    use std::collections::HashMap;
    use strfmt::strfmt;
    use welds::{state::DbState, Client, Row, WeldsError};
    use welds_connections::ExecuteResult;

    // const WHERE_COMMAND: &'static str = "where_command";
    // const FILTERED_WHERE_CLAUSE: &'static str = "filteredwhereclause";
    // const FILTERED_TABLE_CONDITIONS: &'static str = "filtered_table_conditions";

    // const SORT_JOINING: &'static str = "sort_joining";
    // const SORTED_JOINED_VALUE: &'static str = "sorted_joined_value";
    // const SORTED_VALUE_STATEMENT: &'static str = ",sortedvalues.value AS value";
    // const FORM_VALUE_ID_COLUMN: &'static str = "form_value_id_column";
    // const FORM_VALUE_ID_COLUMN_STATEMENT: &'static str = ",formvalues.id AS formvalueId";

    // fn setSortingPlaceholder(
    //     source: &str,
    //     vars: &mut HashMap<String, String>,
    //     value: &str,
    //     sql: &str,
    // ) -> String {
    //     vars.insert(SORTED_JOINED_VALUE.to_string(), value.to_string());
    //     vars.insert(SORT_JOINING.to_string(), sql.to_string());
    //     strfmt(source, &vars).unwrap_or_default()
    // }

    // fn setSelfSkippedFormats(source: &str, vars: &mut HashMap<String, String>) -> String {
    //     vars.insert(
    //         FORM_VALUE_ID_COLUMN.to_string(),
    //         format!("{{{}}}", FORM_VALUE_ID_COLUMN),
    //     );
    //     vars.insert(
    //         SORTED_JOINED_VALUE.to_string(),
    //         format!("{{{}}}", SORTED_JOINED_VALUE),
    //     );
    //     vars.insert(SORT_JOINING.to_string(), format!("{{{}}}", SORT_JOINING));
    //     strfmt(source, &vars).unwrap_or_default()
    // }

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
            let envelope = strfmt(expressionEnvelope.as_ref().unwrap(), &vars).unwrap_or_default();
            sqlBuilder.append(envelope);
        } else {
            sqlBuilder.append(format!("{}\n{}", sqlExpression, sqlExtension));
        }
    }

    fn buildStandardQuerySequence(sqlBuilder: &mut string_builder::Builder, sqlQuery: &str) {
        let mut tmpBuilder = string_builder::Builder::default();
        tmpBuilder.append(sqlQuery);
        sqlBuilder.append(tmpBuilder.string().unwrap());
    }

    // fn buildStandardQuerySequence(
    //     sqlBuilder: &mut string_builder::Builder,
    //     expressionEnvelope: Option<&String>,
    //     sqlSelectionHeader: &str,
    //     sqlExtension: &str,
    // ) {
    //     let sqlExpression = sqlSelectionHeader.to_string();
    //     let mut vars: HashMap<String, String> = HashMap::new();
    //     vars.insert(WHERE_COMMAND.to_string(), String::default());
    //     vars.insert(FILTERED_WHERE_CLAUSE.to_string(), String::default());

    //     let substSqlExtension = strfmt(&sqlExtension, &vars).unwrap_or_default();

    //     let mut tmpBuilder = string_builder::Builder::default();
    //     buildQuerySequence(
    //         &mut tmpBuilder,
    //         expressionEnvelope,
    //         &sqlExpression,
    //         &substSqlExtension,
    //     );

    //     let mut vars: HashMap<String, String> = HashMap::new();
    //     vars.insert(FILTERED_TABLE_CONDITIONS.to_string(), String::default());
    //     sqlBuilder.append(setSelfSkippedFormats(
    //         &tmpBuilder.string().unwrap(),
    //         &mut vars,
    //     ));
    // }

    // fn hasBlankConditions(
    //     filterrules: Vec<&(String, ColumnFilter)>,
    // ) -> Vec<(String, Option<FilterFunctionKey>)> {
    //     let mut foundConditions = Vec::default();
    //     let _ = filterrules
    //         .iter()
    //         .map(|x| {
    //             let found =
    //                 x.1.rule
    //                     .iter()
    //                     .find(|y| y.0 .1.is_some() && y.0 .1.unwrap() == FilterFunctionKey::BLANK);
    //             if found.is_some() {
    //                 foundConditions.push((x.0.clone(), found.unwrap().0 .1));
    //             }
    //         })
    //         .collect::<Vec<_>>();
    //     foundConditions
    // }

    fn buildFilterFunctionConditions(
        filterRun: &mut i32,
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
                //Some(FilterFunctionKey::BLANK) => FILTER_NOTBLANK_PART,
                Some(FilterFunctionKey::NOTBLANK) => FILTER_NOTBLANK_PART,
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
                    if filter.index < filterConjunctions.as_ref().unwrap().len() {
                        filterConjunction = filterConjunctions
                            .as_ref()
                            .unwrap()
                            .iter()
                            .nth(filter.index)
                            .unwrap();
                    }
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
                    Ok(FilterTableKey::INTEGER) => {
                        filteredTableDecleration =
                            FILTERED_PATIENT_ID_LIST_INTEGER_TABLE.format(&[index]);
                        sqlDeclerations.append(format!(
                            "{}\n",
                            DECLARE_FILTERED_PATIENT_IDLIST.format(&[&filteredTableDecleration])
                        ));
                        formlistValue = VALUEIDLIST_VALUE.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_INTEGERVALUES).unwrap()
                    }
                    Ok(FilterTableKey::FLOAT) => {
                        filteredTableDecleration =
                            FILTERED_PATIENT_ID_LIST_FLOAT_TABLE.format(&[index]);
                        sqlDeclerations.append(format!(
                            "{}\n",
                            DECLARE_FILTERED_PATIENT_IDLIST.format(&[&filteredTableDecleration])
                        ));
                        formlistValue = VALUEIDLIST_VALUE.to_string();
                        getViewFilterPartQuery(QUERY_VIEWFILTERPART_FLOATVALUES).unwrap()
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
                        .append(VIEW_FORM_WHERECLAUSE_PART1.format(&[&filteredTableDecleration]));
                    sqlFormValueWhereClause.append(format!(
                        "\nAND {}",
                        VIEW_FORM_WHERECLAUSE_PART2.format(&[&filteredTableDecleration])
                    ));
                } else {
                    sqlFieldIds.append(format!(
                        "\n\t\t\tOR ({})",
                        VIEW_FIELD_ID_PART.format(&[&column])
                    ));
                    sqlFormValueWhereClause.append(format!(
                        "\nAND {}",
                        VIEW_FORM_WHERECLAUSE_PART1.format(&[&filteredTableDecleration])
                    ));
                    sqlFormValueWhereClause.append(format!(
                        "\nAND {}",
                        VIEW_FORM_WHERECLAUSE_PART2.format(&[&filteredTableDecleration])
                    ));
                }

                let mut conditionBuilder = string_builder::Builder::default();
                let mut filterRun = 0;

                buildFilterFunctionConditions(
                    &mut filterRun,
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
                let formValueQuery = strfmt(&subquery, &vars).unwrap_or_default();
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

            viewFilterMainPart = strfmt(&viewFilterMainPart, &vars).unwrap_or_default();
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

            let mut index = 0;
            sqlBuilder.append("AND (");
            for (column, filter) in foundFilterRules.iter() {
                if prevColumn.is_some() && !prevColumn.as_ref().unwrap().eq(column) {
                    let mut filterConjunction = "AND";
                    if filterConjunctions.is_some() {
                        if index < filterConjunctions.as_ref().unwrap().len() {
                            filterConjunction = filterConjunctions
                                .as_ref()
                                .unwrap()
                                .iter()
                                .nth(index)
                                .unwrap();
                            index += 1;
                        }
                    }
                    sqlBuilder.append(format!(")\n\t{} (", filterConjunction));
                }

                let formListValue = column.to_string();
                buildFilterFunctionConditions(
                    &mut filterRun,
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
        sqlQuery: &mut String,
        filterQuery: Option<&FilterRoot>,
    ) -> anyhow::Result<String, WeldsError> {
        //let mut sortColumnId = None;
        //let mut sortDirection = String::default();
        let mut builder = string_builder::Builder::default();
        buildStandardQuerySequence(&mut builder, &sqlQuery);
        if filterQuery.is_some() {}

        //let mut filterConjunctions = None;
        //let mut filterrules = None;

        // if filterQuery.is_some() {
        //     filterrules =
        //         getFilterruleQueryValueByColumn(filterQuery.unwrap(), &mut filterConjunctions);
        //     if let Some(filterRules) = filterrules.as_mut() {
        //         let foundFilterRules = filterRules
        //             .iter()
        //             .filter(|x| {
        //                 x.1.type_field
        //                     .eq(&PivotColumnType::Id.to_string().to_lowercase())
        //             })
        //             .collect::<Vec<_>>();

        //         *blankConditions = hasBlankConditions(foundFilterRules);
        //         if !blankConditions.is_empty() {
        //             let lenBefore = filterRules.len();
        //             for bc in blankConditions.iter() {
        //                 filterRules.retain(|x| x.0 != bc.0);
        //             }
        //             let afterlen = lenBefore - filterRules.len();

        //             filterConjunctions = filterConjunctions.as_ref().map(|fc| {
        //                 fc.iter()
        //                     .cloned()
        //                     .take(fc.len().saturating_sub(afterlen))
        //                     .collect::<Vec<_>>()
        //             });
        //         }
        //     }
        // } else {
        //     buildStandardQuerySequence(
        //         &mut builder,
        //         expressionEnvelope,
        //         sqlSelectionHeader,
        //         sqlExtension,
        //     );
        // }

        // if let Some(filterRoot) = filterQuery {
        //     //let mut hasBuildFilterrulesQuery = false;
        //     //if blankConditions.is_empty() {
        //     let hasBuildFilterrulesQuery = filterrules.is_some();
        //     if let Some(filterRules) = filterrules.as_ref() {
        //         let mut sqlFormValueWhereClause = string_builder::Builder::default();
        //         let hasFilterById = buildSqlTableFilterQueryById(
        //             &mut builder,
        //             &filterRules,
        //             filterConjunctions.as_ref(),
        //             &mut sqlFormValueWhereClause,
        //         )?;
        //         if expressionEnvelope.is_some() {
        //             // is for row counting
        //             let mut tmpBuilder = string_builder::Builder::default();
        //             buildSqlTableFilterQueryByName(
        //                 &mut tmpBuilder,
        //                 &filterRules,
        //                 filterConjunctions.as_ref(),
        //             )?;

        //             let mut vars: HashMap<String, String> = HashMap::new();
        //             vars.insert(
        //                 FILTERED_TABLE_CONDITIONS.to_string(),
        //                 tmpBuilder.string().unwrap_or_default(),
        //             );

        //             let sqlExpression = setSelfSkippedFormats(&sqlSelectionHeader, &mut vars);
        //             let mut substSqlExtension = sqlExtension.to_string();

        //             let mut filteredvars: HashMap<String, String> = HashMap::new();

        //             let mut whereClause = String::default();
        //             if hasFilterById {
        //                 whereClause = sqlFormValueWhereClause.string().unwrap_or_default();
        //                 if !whereClause.is_empty() {
        //                     whereClause = format!("AND {}", whereClause);
        //                 }
        //             }

        //             filteredvars.insert(FILTERED_WHERE_CLAUSE.to_string(), whereClause);
        //             if substSqlExtension.find(WHERE_COMMAND).is_some() {
        //                 if hasFilterById {
        //                     filteredvars.insert(WHERE_COMMAND.to_string(), WHERE.to_string());
        //                 } else {
        //                     filteredvars.insert(WHERE_COMMAND.to_string(), String::default());
        //                 }
        //             }

        //             substSqlExtension = strfmt(&sqlExtension, &filteredvars).unwrap_or_default();
        //             buildQuerySequence(
        //                 &mut builder,
        //                 expressionEnvelope,
        //                 &sqlExpression,
        //                 &substSqlExtension,
        //             );
        //         } else {
        //             let mut tmpBuilder = string_builder::Builder::default();
        //             buildSqlTableFilterQueryByName(
        //                 &mut tmpBuilder,
        //                 &filterRules,
        //                 filterConjunctions.as_ref(),
        //             )?;

        //             let mut vars: HashMap<String, String> = HashMap::new();
        //             vars.insert(
        //                 FILTERED_TABLE_CONDITIONS.to_string(),
        //                 tmpBuilder.string().unwrap_or_default(),
        //             );

        //             let sqlExpression = setSelfSkippedFormats(&sqlSelectionHeader, &mut vars);

        //             let mut substSqlExtension = sqlExtension.to_string();

        //             let mut filteredvars: HashMap<String, String> = HashMap::new();

        //             let mut whereClause = String::default();
        //             if hasFilterById {
        //                 whereClause = sqlFormValueWhereClause.string().unwrap_or_default();
        //                 if !whereClause.is_empty() {
        //                     whereClause = format!("AND {}", whereClause);
        //                 }
        //             }
        //             filteredvars.insert(FILTERED_WHERE_CLAUSE.to_string(), whereClause);

        //             if substSqlExtension.find(WHERE_COMMAND).is_some() {
        //                 if hasFilterById {
        //                     filteredvars.insert(WHERE_COMMAND.to_string(), WHERE.to_string());
        //                 } else {
        //                     filteredvars.insert(WHERE_COMMAND.to_string(), String::default());
        //                 }
        //             }

        //             substSqlExtension = strfmt(&sqlExtension, &filteredvars).unwrap_or_default();
        //             buildQuerySequence(
        //                 &mut builder,
        //                 expressionEnvelope,
        //                 &sqlExpression,
        //                 &substSqlExtension,
        //             );
        //         }
        //     }
        //     //}

        //     if !hasBuildFilterrulesQuery {
        //         buildStandardQuerySequence(
        //             &mut builder,
        //             expressionEnvelope,
        //             sqlSelectionHeader,
        //             sqlExtension,
        //         );
        //     }

        //     if expressionEnvelope.is_none() {
        //         // only for data selection
        //         // handle sorting and pagination
        //         let mut sortColumn: Option<ColumnSort> = None;
        //         if let Some(sorting) = filterRoot.tablefilterquery.properties.sorting.as_ref() {
        //             sortColumn = ColumnSort::build(
        //                 &sorting.type_field,
        //                 &format!("{}+{}", sorting.column, sorting.order),
        //             );
        //         }

        //         if let Some(sort) = sortColumn.as_ref() {
        //             let sortRule = match sort.rule {
        //                 SortRule::ASC => SORT_ASC_PART,
        //                 SortRule::DESC => SORT_DESC_PART,
        //                 _ => {
        //                     return Err(WeldsError::Other(anyhow::anyhow!(
        //                         "Sort rule is invalid: is {}",
        //                         sort.rule
        //                     )));
        //                 }
        //             };

        //             sortDirection = sort.rule.to_string().to_uppercase();
        //             let mut sortComplete = sortRule.format(&[sort.columnName.clone()]);
        //             if sort
        //                 .type_field
        //                 .eq(&PivotColumnType::Id.to_string().to_lowercase())
        //             {
        //                 sortColumnId = Some(sort.columnName.clone());
        //                 sortComplete = sortRule.format(&["value"]);
        //             }

        //             builder.append(format!("\n{}", sortComplete));
        //         }

        //         let mut startrow = 1;
        //         if let Some(start) = filterRoot.tablefilterquery.properties.startrow.as_ref() {
        //             startrow = start.minimum;
        //             if startrow < 1 {
        //                 startrow = 1;
        //             }

        //             if startrow >= 1 {
        //                 let offset = STARTROW_PART.format(&[&(startrow - 1).to_string()]);
        //                 if sortColumn.is_some() {
        //                     builder.append(format!("\n{}", offset));
        //                 } else {
        //                     let orderBy = ORDER_BY_PART.format(&["id"]);
        //                     builder.append(format!("\n{}\n{}", orderBy, offset));
        //                 }
        //             } else {
        //                 return Err(WeldsError::Other(anyhow::anyhow!(
        //                     "Start row must not less then 1 but is {}",
        //                     startrow
        //                 )));
        //             }
        //         }

        //         if let Some(endrow) = filterRoot.tablefilterquery.properties.endrow.as_ref() {
        //             if endrow.maximum >= startrow {
        //                 let fetchNext =
        //                     ENDROW_PART.format(&[&(endrow.maximum - startrow + 1).to_string()]);
        //                 builder.append(format!("\n{}", fetchNext));
        //             } else {
        //                 return Err(WeldsError::Other(anyhow::anyhow!(
        //                     "End row must not less then startrow but is {}",
        //                     endrow.maximum
        //                 )));
        //             }
        //         }
        //     }
        // }

        let builderString = builder.string().unwrap();

        // if let Some(sortfieldId) = sortColumnId {
        //     let mut viewFilterSortingPart =
        //         getViewFilterPartQuery(QUERY_VIEWFILTERPART_SORTING).unwrap();

        //     let mut vars: HashMap<String, String> = HashMap::new();
        //     vars.insert("FIELDID".to_string(), format!("'{}'", sortfieldId));
        //     vars.insert("DIRECTION".to_string(), format!("'{}'", sortDirection));
        //     viewFilterSortingPart = strfmt(&viewFilterSortingPart, &vars).unwrap_or_default();
        //     builderString = viewFilterSortingPart + "\n" + &builderString;

        //     vars = HashMap::new();

        //     if filterrules.is_some() {
        //         vars.insert(
        //             FORM_VALUE_ID_COLUMN.to_string(),
        //             FORM_VALUE_ID_COLUMN_STATEMENT.to_string(),
        //         );
        //     } else {
        //         vars.insert(FORM_VALUE_ID_COLUMN.to_string(), String::default());
        //     }

        //     builderString = setSortingPlaceholder(
        //         &builderString,
        //         &mut vars,
        //         SORTED_VALUE_STATEMENT,
        //         sortJoinigQuery,
        //     );
        // } else {
        //     let mut vars: HashMap<String, String> = HashMap::new();
        //     if filterrules.is_some() {
        //         vars.insert(
        //             FORM_VALUE_ID_COLUMN.to_string(),
        //             FORM_VALUE_ID_COLUMN_STATEMENT.to_string(),
        //         );
        //     } else {
        //         vars.insert(FORM_VALUE_ID_COLUMN.to_string(), String::default());
        //     }

        //     builderString = setSortingPlaceholder(
        //         &builderString,
        //         &mut vars,
        //         &String::default(),
        //         &String::default(),
        //     );
        // }

        Ok(builderString)
    }
}
