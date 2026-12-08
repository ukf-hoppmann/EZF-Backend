//! Molgen persistence adapter for counting process-view rows.

use crate::{
    Adapters::Reading::Molgen::MolgenProcessSource,
    Application::view_row_count::{ GetViewRowCountRequest, ViewRowCountSource },
};
use FilterContracts::FilterRoot;
use crate::Support::read_sql_asset;
use DatabaseContracts::{
    DatabaseParameter,
    DatabaseRequest,
    DatabaseType,
    DatabaseValue,
    QueryRequest,
    ResultColumn,
    ResultSet,
};
use rust_embed::RustEmbed;
use serde::Serialize;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const VIEW_ROW_COUNT_QUERY: &str = "get_process_view_rows.sql";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SqlFilter {
    column_label: String,
    logic: Option<String>,
    conditions: Vec<SqlCondition>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SqlCondition {
    json_key: String,
    operator: String,
    value: Option<String>,
}

fn filter_value_key(filter_type: &str, pivot: &str, table: &str) -> Result<String, String> {
    match filter_type.to_ascii_uppercase().as_str() {
        "NAME" => Ok(pivot.to_owned()),
        "ID" =>
            match table.to_ascii_uppercase().as_str() {
                "STR" => Ok("textValue".to_owned()),
                "DATE" => Ok("dateValue".to_owned()),
                "INTEGER" | "FLOAT" => Ok("numberValue".to_owned()),
                "BOOL" => Ok("boolValue".to_owned()),
                "ENUM" => Ok("enumValue".to_owned()),
                "FORM" => Ok("formFormValue".to_owned()),
                _ => Err(format!("invalid filter table key '{table}'")),
            }
        _ => Err(format!("invalid filter column type '{filter_type}'")),
    }
}

fn filter_operator(function: &str, raw: &str) -> Result<(&'static str, Option<String>), String> {
    match function.to_ascii_uppercase().as_str() {
        "CONTAINS" => Ok(("LIKE", Some(format!("%{raw}%")))),
        "NOTCONTAINS" => Ok(("NOT LIKE", Some(format!("%{raw}%")))),
        "EQUALS" => Ok(("=", Some(raw.to_owned()))),
        "NOTEQUAL" => Ok(("!=", Some(raw.to_owned()))),
        "STARTSWITH" => Ok(("LIKE", Some(format!("{raw}%")))),
        "ENDSWITH" => Ok(("LIKE", Some(format!("%{raw}")))),
        "LESSTHAN" => Ok(("<", Some(raw.to_owned()))),
        "LESSTHANOREQUAL" => Ok(("<=", Some(raw.to_owned()))),
        "GREATERTHAN" => Ok((">", Some(raw.to_owned()))),
        "GREATERTHANOREQUAL" => Ok((">=", Some(raw.to_owned()))),
        "BLANK" => Ok(("IS NULL", None)),
        "NOTBLANK" => Ok(("IS NOT NULL", None)),
        _ => Err(format!("invalid filter function '{function}'")),
    }
}

fn compile_conditions(
    expression: &str,
    json_key: &str,
    boolean_value: bool
) -> Result<Vec<SqlCondition>, String> {
    let parts = expression.split('+').collect::<Vec<_>>();
    let mut conditions = Vec::new();
    let mut cursor = 0usize;
    while cursor < parts.len() {
        if cursor > 0 {
            match parts[cursor].to_ascii_uppercase().as_str() {
                "AND" | "OR" => {
                    cursor += 1;
                }
                value => {
                    return Err(format!("invalid filter conjunction '{value}'"));
                }
            }
        }

        let token = parts.get(cursor).ok_or_else(|| "missing filter function".to_owned())?;

        // Boolean ID filters emitted by MolgenProcessViewRows may use the
        // literal expression directly ("true" / "false") instead of the
        // general FUNCTION+VALUE form used by other filter types. Treat the
        // literal as an equality condition. BLANK and NOTBLANK are unary
        // functions and therefore intentionally consume no value token.
        let (function, raw, consumed) = if
            boolean_value &&
            matches!(token.to_ascii_lowercase().as_str(), "true" | "false")
        {
            ("EQUALS", *token, 1usize)
        } else if matches!(token.trim().to_ascii_uppercase().as_str(), "BLANK" | "NOTBLANK") {
            (*token, "", 1usize)
        } else {
            let raw = parts
                .get(cursor + 1)
                .ok_or_else(|| format!("missing value for filter function '{token}'"))?;
            (*token, *raw, 2usize)
        };
        cursor += consumed;

        let normalized = if
            boolean_value &&
            !matches!(function.trim().to_ascii_uppercase().as_str(), "BLANK" | "NOTBLANK")
        {
            match raw.to_ascii_lowercase().as_str() {
                "true" => "1".to_owned(),
                "false" => "0".to_owned(),
                _ => {
                    return Err(format!("invalid boolean filter value '{raw}'"));
                }
            }
        } else {
            raw.to_owned()
        };
        let (operator, value) = filter_operator(function, &normalized)?;
        conditions.push(SqlCondition {
            json_key: json_key.to_owned(),
            operator: operator.to_owned(),
            value,
        });
    }
    if conditions.is_empty() {
        return Err("filter expression contains no conditions".to_owned());
    }
    Ok(conditions)
}

pub(crate) fn compile_filter(root: Option<&FilterRoot>) -> Result<String, String> {
    let Some(filtering) = root.and_then(|root| {
        root.tablefilterquery.properties.filtering.as_ref()
    }) else {
        return Ok("[]".to_owned());
    };

    let mut filters = Vec::with_capacity(filtering.columns.len());
    for (index, column) in filtering.columns.iter().enumerate() {
        let json_key = filter_value_key(&column.type_field, &column.pivot, &column.table)?;
        filters.push(SqlFilter {
            column_label: if column.type_field.eq_ignore_ascii_case("NAME") {
                "STATIC".to_owned()
            } else {
                column.pivot.clone()
            },
            // Preserve the conjunction assignment of the legacy query engine.
            logic: filtering.conjunctions
                .as_ref()
                .and_then(|values| values.get(index.saturating_sub(1)))
                .cloned(),
            conditions: compile_conditions(
                &column.expression,
                &json_key,
                column.type_field.eq_ignore_ascii_case("ID") &&
                    column.table.eq_ignore_ascii_case("BOOL")
            )?,
        });
    }
    serde_json::to_string(&filters).map_err(|error| error.to_string())
}

fn execute_query(request: QueryRequest) -> Result<ResultSet, String> {
    PluginContracts::ApiContract::execute_database_query(
        DatabaseRequest::Query(request),
        "view-row-count"
    )
}

pub(crate) fn parse_filter(
    value: Option<&serde_json::Value>
) -> Result<Option<FilterRoot>, String> {
    value
        .map(|value|
            serde_json
                ::from_value::<FilterRoot>(value.clone())
                .map_err(|error| format!("invalid process-view filter: {error}"))
        )
        .transpose()
}

fn build_query(request: &GetViewRowCountRequest) -> Result<QueryRequest, String> {
    let filter = parse_filter(request.filter.as_ref())?;
    let statement = read_sql_asset::<SqlAssets>(VIEW_ROW_COUNT_QUERY).ok_or_else(||
        format!("ProcessTracker SQL asset '{VIEW_ROW_COUNT_QUERY}' is missing")
    )?;
    Ok(QueryRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Uuid(request.process_id)),
            DatabaseParameter::new(DatabaseValue::Text(compile_filter(filter.as_ref())?)),
            DatabaseParameter::new(DatabaseValue::Bool(request.include_inactives))
        ],
        columns: vec![ResultColumn::new("total_count", DatabaseType::I32)],
    })
}

fn map_result(result_set: ResultSet) -> Result<u32, String> {
    let row = result_set.rows
        .first()
        .ok_or_else(|| "view-row-count query returned no row".to_owned())?;
    match row.get("total_count") {
        Some(DatabaseValue::I32(value)) =>
            u32::try_from(*value).map_err(|_| format!("invalid negative row count '{value}'")),
        Some(DatabaseValue::Null(_)) =>
            Err("view-row-count column 'total_count' is NULL".to_owned()),
        Some(_) => Err("view-row-count column 'total_count' has an unexpected type".to_owned()),
        None => Err("view-row-count column 'total_count' is missing".to_owned()),
    }
}

impl ViewRowCountSource for MolgenProcessSource {
    fn get_view_row_count(
        &self,
        _user_id: &str,
        request: &GetViewRowCountRequest
    ) -> Result<u32, String> {
        map_result(execute_query(build_query(request)?)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FilterContracts::{ Column, Filtering };
    use DatabaseContracts::{ DatabaseColumn, DatabaseRow };

    #[test]
    fn query_binds_process_id_and_filter_json() {
        let query = build_query(
            &(GetViewRowCountRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                filter: None,
                include_inactives: true,
            })
        ).expect("embedded count SQL must exist");

        assert_eq!(query.parameters.len(), 3);
        assert_eq!(query.columns, vec![ResultColumn::new("total_count", DatabaseType::I32)]);
        assert!(matches!(&query.parameters[0].value, DatabaseValue::Uuid(_)));
        assert_eq!(&query.parameters[1].value, &DatabaseValue::Text("[]".to_owned()));
        assert_eq!(&query.parameters[2].value, &DatabaseValue::Bool(true));
        assert!(query.statement.contains("AND (@includeInactives = 1 OR pv.active = 1)"));
        assert!(!query.statement.contains("rankedInactiveProcessValues"));
        assert!(!query.statement.contains("inactive_rank"));
        assert!(!query.statement.contains("created_at DESC"));

        let active_only_query = build_query(
            &(GetViewRowCountRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                filter: None,
                include_inactives: false,
            })
        ).expect("embedded count SQL must exist for active-only request");
        assert_eq!(&active_only_query.parameters[2].value, &DatabaseValue::Bool(false));
        assert!(active_only_query.statement.contains("AND (@includeInactives = 1 OR pv.active = 1)"));
    }

    #[test]
    fn filter_is_compiled_to_the_existing_sql_contract() {
        let mut root = FilterRoot::default();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            conjunctions: Some(vec!["AND".to_owned()]),
            columns: vec![Column {
                type_field: "NAME".to_owned(),
                pivot: "last_name".to_owned(),
                expression: "CONTAINS+Miller".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        });

        let json = compile_filter(Some(&root)).expect("filter should compile");
        assert!(json.contains("\"columnLabel\":\"STATIC\""));
        assert!(json.contains("\"jsonKey\":\"last_name\""));
        assert!(json.contains("\"value\":\"%Miller%\""));
    }

    #[test]
    fn boolean_literal_true_is_compiled_as_equality() {
        let mut root = FilterRoot::default();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            columns: vec![Column {
                type_field: "ID".to_owned(),
                table: "BOOL".to_owned(),
                pivot: "447481bc-47f6-417a-b130-6bfe2d5ca0a4".to_owned(),
                expression: "true".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        });

        let json = compile_filter(Some(&root)).expect("boolean literal filter should compile");
        assert!(json.contains("\"jsonKey\":\"boolValue\""));
        assert!(json.contains("\"operator\":\"=\""));
        assert!(json.contains("\"value\":\"1\""));
    }

    #[test]
    fn boolean_literal_false_is_compiled_as_equality() {
        let mut root = FilterRoot::default();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            columns: vec![Column {
                type_field: "ID".to_owned(),
                table: "BOOL".to_owned(),
                pivot: "447481bc-47f6-417a-b130-6bfe2d5ca0a4".to_owned(),
                expression: "false".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        });

        let json = compile_filter(Some(&root)).expect("boolean literal filter should compile");
        assert!(json.contains("\"jsonKey\":\"boolValue\""));
        assert!(json.contains("\"operator\":\"=\""));
        assert!(json.contains("\"value\":\"0\""));
    }

    #[test]
    fn boolean_literals_can_be_combined_with_conjunctions() {
        let mut root = FilterRoot::default();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            columns: vec![Column {
                type_field: "ID".to_owned(),
                table: "BOOL".to_owned(),
                pivot: "447481bc-47f6-417a-b130-6bfe2d5ca0a4".to_owned(),
                expression: "true+OR+false".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        });

        let json = compile_filter(Some(&root)).expect(
            "combined boolean literal filter should compile"
        );
        assert_eq!(json.matches("\"jsonKey\":\"boolValue\"").count(), 2);
        assert_eq!(json.matches("\"operator\":\"=\"").count(), 2);
        assert!(json.contains("\"value\":\"1\""));
        assert!(json.contains("\"value\":\"0\""));
    }

    #[test]
    fn blank_filter_is_compiled_as_unary_is_null_condition() {
        let mut root = FilterRoot::default();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            columns: vec![Column {
                type_field: "NAME".to_owned(),
                pivot: "first_name".to_owned(),
                expression: "BLANK".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        });

        let json = compile_filter(Some(&root)).expect("BLANK filter should compile");
        assert!(json.contains("\"jsonKey\":\"first_name\""));
        assert!(json.contains("\"operator\":\"IS NULL\""));
        assert!(json.contains("\"value\":null"));
    }

    #[test]
    fn notblank_filter_is_compiled_as_unary_is_not_null_condition() {
        let mut root = FilterRoot::default();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            columns: vec![Column {
                type_field: "NAME".to_owned(),
                pivot: "last_name".to_owned(),
                expression: "NOTBLANK".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        });

        let json = compile_filter(Some(&root)).expect("NOTBLANK filter should compile");
        assert!(json.contains("\"jsonKey\":\"last_name\""));
        assert!(json.contains("\"operator\":\"IS NOT NULL\""));
        assert!(json.contains("\"value\":null"));
    }

    #[test]
    fn blank_and_notblank_filters_support_conjunctions() {
        let mut root = FilterRoot::default();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            columns: vec![Column {
                type_field: "NAME".to_owned(),
                pivot: "first_name".to_owned(),
                expression: "BLANK+AND+NOTBLANK".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        });

        let json = compile_filter(Some(&root)).expect(
            "BLANK/NOTBLANK filter with AND should compile"
        );
        assert_eq!(json.matches("\"jsonKey\":\"first_name\"").count(), 2);
        assert_eq!(json.matches("\"value\":null").count(), 2);
        assert!(json.contains("\"operator\":\"IS NULL\""));
        assert!(json.contains("\"operator\":\"IS NOT NULL\""));
    }

    #[test]
    fn blank_and_notblank_filters_support_or_conjunctions() {
        let mut root = FilterRoot::default();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            columns: vec![Column {
                type_field: "NAME".to_owned(),
                pivot: "first_name".to_owned(),
                expression: "BLANK+OR+NOTBLANK".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        });

        let json = compile_filter(Some(&root)).expect(
            "BLANK/NOTBLANK filter with OR should compile"
        );
        assert_eq!(json.matches("\"jsonKey\":\"first_name\"").count(), 2);
        assert_eq!(json.matches("\"value\":null").count(), 2);
        assert!(json.contains("\"operator\":\"IS NULL\""));
        assert!(json.contains("\"operator\":\"IS NOT NULL\""));
    }

    #[test]
    fn result_maps_the_typed_count() {
        let count = map_result(ResultSet {
            rows: vec![DatabaseRow {
                columns: vec![DatabaseColumn {
                    name: "total_count".to_owned(),
                    value: DatabaseValue::I32(42),
                }],
            }],
        }).expect("count should map");
        assert_eq!(count, 42);
    }
}
