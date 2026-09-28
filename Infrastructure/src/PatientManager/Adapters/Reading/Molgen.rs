//! MolgenDB adapter for the PatientManager patient-list source port.
//!
//! This is the first migration slice out of the legacy MolgenDB patient-list implementation.
//! The adapter talks only through `DatabaseContracts::DatabaseRequest` and maps the neutral
//! database result into `PatientCore` at the application boundary.

use UseCases::PatientManager::Application::patient_list::{
    GetPatientListRequest,
    PatientListSource,
};
use Common::{
    Database::read_sql_asset,
    Helper::Functions::DecodeBase64,
    Net::get_url_query_value_by_key,
};
use DatabaseContracts::{
    DatabaseParameter,
    DatabaseRequest,
    DatabaseResponse,
    DatabaseRow,
    DatabaseType,
    DatabaseValue,
    QueryRequest,
    ResultColumn,
    ResultSet,
};
use Entities::Data::PatientCore::{ Identifier, PatientCore, Sex };
use serde_json::json;
use std::collections::BTreeMap;
use uuid::Uuid;
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "src/PatientManager/sql/"]
struct SqlAssets;

const DATABASE_PLUGIN: &str = "MolgenDB";
const PATIENT_TABLE: &str = "patients";
const TABLE_QUERY_KEY: &str = "table";
const FILTER_QUERY_KEY: &str = "filter";

const PATIENT_LIST_SQL: &str = "patientRowResultData.sql";
const PATIENT_IDENTIFIER_SQL: &str = "patientIdentifierListResultData.sql";

#[derive(Debug, Default)]
pub(crate) struct MolgenPatientSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterValueType<'a> {
    Static(&'a str),
}

impl<'a> FilterValueType<'a> {
    fn json_key(self) -> &'a str {
        match self {
            Self::Static(value) => value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FilterConditions {
    conditions: Vec<serde_json::Value>,
    logic: Option<String>,
}

fn database_error(message: impl Into<String>) -> String {
    message.into()
}

fn required_text(row: &DatabaseRow, name: &str) -> Result<String, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(value.clone()),
        Some(DatabaseValue::Null(_)) => Err(format!("patient column '{name}' is NULL")),
        Some(_) => Err(format!("patient column '{name}' has an unexpected type")),
        None => Err(format!("patient column '{name}' is missing")),
    }
}

fn required_uuid(row: &DatabaseRow, name: &str) -> Result<Uuid, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("patient column '{name}' is NULL")),
        Some(_) => Err(format!("patient column '{name}' has an unexpected type")),
        None => Err(format!("patient column '{name}' is missing")),
    }
}

fn optional_text(row: &DatabaseRow, name: &str) -> Result<Option<String>, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(Some(value.clone())),
        Some(DatabaseValue::Null(DatabaseType::Text)) => Ok(None),
        Some(_) => Err(format!("patient identifier column '{name}' has an unexpected type")),
        None => Err(format!("patient identifier column '{name}' is missing")),
    }
}

fn optional_date_as_json(row: &DatabaseRow, name: &str) -> Result<serde_json::Value, String> {
    match row.get(name) {
        Some(DatabaseValue::Date(value)) => Ok(json!(value.format("%Y-%m-%d").to_string())),
        Some(DatabaseValue::Null(DatabaseType::Date)) => Ok(json!("")),
        Some(_) => Err(format!("patient column '{name}' has an unexpected type")),
        None => Err(format!("patient column '{name}' is missing")),
    }
}

fn map_sex(value: &str) -> Sex {
    match value.trim().to_ascii_lowercase().as_str() {
        "f" | "female" | "weiblich" => Sex::Female,
        "m" | "male" | "männlich" | "maennlich" => Sex::Male,
        _ => Sex::Unknown,
    }
}

fn map_patient_row(
    row: &DatabaseRow,
    identifiers: &BTreeMap<Uuid, Vec<Identifier>>
) -> Result<PatientCore, String> {
    let patient_id = required_uuid(row, "Id")?;
    let identifiers = identifiers
        .get(&patient_id)
        .cloned()
        .filter(|items| !items.is_empty());

    Ok(PatientCore {
        id: Some(patient_id.to_string()),
        first_name: required_text(row, "first_name")?,
        last_name: required_text(row, "last_name")?,
        primary_hospital_id: required_text(row, "primary_hospital_id")?,
        date_of_birth: optional_date_as_json(row, "date_of_birth")?,
        sex: map_sex(&required_text(row, "sex")?),
        identifiers,
    })
}

fn build_patient_query(filter_uri: &str, user_ids: &[Uuid]) -> Result<QueryRequest, String> {
    let (statement, filter_json) = build_patient_sql(filter_uri, user_ids)?;

    Ok(QueryRequest {
        statement,
        parameters: vec![DatabaseParameter::new(DatabaseValue::Text(filter_json))],
        columns: vec![
            ResultColumn::new("Id", DatabaseType::Uuid),
            ResultColumn::new("primary_hospital_id", DatabaseType::Text),
            ResultColumn::new("first_name", DatabaseType::Text),
            ResultColumn::new("last_name", DatabaseType::Text),
            ResultColumn::new("date_of_birth", DatabaseType::Date),
            ResultColumn::new("sex", DatabaseType::Text)
        ],
    })
}

fn build_identifier_query(patient_ids: &[Uuid]) -> Result<QueryRequest, String> {
    if patient_ids.is_empty() {
        return Err(database_error("cannot build an identifier query without patients"));
    }

    let ids = patient_ids
        .iter()
        .map(|id| format!("'{}'", id))
        .collect::<Vec<_>>()
        .join(",");

    let template = read_sql_asset::<SqlAssets>(PATIENT_IDENTIFIER_SQL).ok_or_else(||
        format!("PatientManager SQL asset '{PATIENT_IDENTIFIER_SQL}' is missing")
    )?;

    Ok(QueryRequest {
        statement: replace_legacy_placeholder(&template, "{}", &ids),
        parameters: Vec::<DatabaseParameter>::new(),
        columns: vec![
            ResultColumn::new("id", DatabaseType::Uuid),
            ResultColumn::new("identifier_type", DatabaseType::Text),
            ResultColumn::new("identifier_value", DatabaseType::Text)
        ],
    })
}

fn build_user_ids_query() -> QueryRequest {
    // Legacy `CreateUserGroupIds` effectively collected all user IDs from the users table.
    // Keep that visibility contract for this migration step; the caller identity is retained
    // as the application-level context, but is not used to narrow the legacy DB scope.
    QueryRequest {
        statement: "SELECT DISTINCT id FROM users".to_owned(),
        parameters: Vec::<DatabaseParameter>::new(),
        columns: vec![ResultColumn::new("id", DatabaseType::Uuid)],
    }
}

fn execute_query(request: QueryRequest, operation: &str) -> Result<ResultSet, String> {
    let plugin_dir = UseCases::GetPluginDatabaseConfigPath(DATABASE_PLUGIN)
        .to_string_lossy()
        .to_string();
    if
        !UseCases::Plugin::Factory
            ::load_plugin_if_missing(DATABASE_PLUGIN, &plugin_dir)
            .map_err(|error| error.to_string())?
    {
        return Err(format!("MolgenDB plugin is not loaded for {operation}"));
    }

    let response = UseCases::Plugin::Factory
        ::with_plugin_by_name(DATABASE_PLUGIN, |plugin| {
            plugin.execute_database(DatabaseRequest::Query(request))
        })
        .ok_or_else(|| format!("MolgenDB plugin is not loaded for {operation}"))?
        .map_err(|error| error.to_string())?;

    match response {
        DatabaseResponse::Query(result_set) => Ok(result_set),
        DatabaseResponse::Execute(_) => {
            Err(format!("MolgenDB returned an execution result for {operation}"))
        }
    }
}

pub(crate) fn execute_database_query(
    request: DatabaseRequest,
    operation: &str
) -> Result<ResultSet, String> {
    let plugin_dir = UseCases::GetPluginDatabaseConfigPath(DATABASE_PLUGIN)
        .to_string_lossy()
        .to_string();
    if
        !UseCases::Plugin::Factory
            ::load_plugin_if_missing(DATABASE_PLUGIN, &plugin_dir)
            .map_err(|error| error.to_string())?
    {
        return Err(format!("MolgenDB plugin is not loaded for {operation}"));
    }

    let response = UseCases::Plugin::Factory
        ::with_plugin_by_name(DATABASE_PLUGIN, |plugin| plugin.execute_database(request))
        .ok_or_else(|| format!("MolgenDB plugin is not loaded for {operation}"))?
        .map_err(|error| error.to_string())?;

    match response {
        DatabaseResponse::Query(result_set) => Ok(result_set),
        DatabaseResponse::Execute(_) => {
            Err(format!("MolgenDB returned an execution result for {operation}"))
        }
    }
}

pub(crate) fn load_user_ids() -> Result<Vec<Uuid>, String> {
    execute_query(build_user_ids_query(), "patient user scope")?
        .rows.iter()
        .map(|row| required_uuid(row, "id"))
        .collect()
}

fn load_identifiers(patient_ids: &[Uuid]) -> Result<BTreeMap<Uuid, Vec<Identifier>>, String> {
    if patient_ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let result_set = execute_query(build_identifier_query(patient_ids)?, "patient identifiers")?;

    let mut identifier_map = BTreeMap::<Uuid, Vec<Identifier>>::new();

    for row in result_set.rows.iter() {
        let patient_id = required_uuid(row, "id")?;
        let Some(identifier_type) = optional_text(row, "identifier_type")? else {
            continue;
        };

        identifier_map
            .entry(patient_id)
            .or_default()
            .push(Identifier {
                identifierType: identifier_type,
                value: optional_text(row, "identifier_value")?,
            });
    }

    Ok(identifier_map)
}

fn replace_legacy_placeholder(template: &str, placeholder: &str, value: &str) -> String {
    template.replace(placeholder, value)
}

pub(crate) fn parse_filter_root(
    filter_uri: &str
) -> Result<Common::Database::Filter::FilterQuery::FilterRoot, String> {
    let Some(encoded) = get_url_query_value_by_key(filter_uri, FILTER_QUERY_KEY) else {
        // The PatientManager API treats the filter URI as optional. With no filter, SQL should
        // simply receive an empty filter set and continue with its default ordering.
        return Ok(Default::default());
    };

    let decoded = DecodeBase64(&encoded).map_err(|_|
        "Filter query is not valid base64".to_owned()
    )?;
    serde_json
        ::from_slice::<Common::Database::Filter::FilterQuery::FilterRoot>(&decoded)
        .map_err(|_| "Filter query JSON is invalid".to_owned())
}

fn parse_filter_function(value: &str) -> Option<(&'static str, &'static str)> {
    match value.trim().to_ascii_uppercase().as_str() {
        "CONTAINS" => Some(("LIKE", "%{}%")),
        "NOTCONTAINS" => Some(("NOT LIKE", "%{}%")),
        "EQUALS" => Some(("=", "{}")),
        "NOTEQUAL" => Some(("!=", "{}")),
        "STARTSWITH" => Some(("LIKE", "{}%")),
        "ENDSWITH" => Some(("LIKE", "%{}")),
        "LESSTHAN" => Some(("<", "{}")),
        "LESSTHANOREQUAL" => Some(("<=", "{}")),
        "GREATERTHAN" => Some((">", "{}")),
        "GREATERTHANOREQUAL" => Some((">=", "{}")),
        "BLANK" => Some(("IS NULL", "")),
        "NOTBLANK" => Some(("IS NOT NULL", "")),
        _ => None,
    }
}

fn resolve_filter_value_type<'a>(
    filter_type: &str,
    column_label: &'a str,
    _table: &str
) -> Result<FilterValueType<'a>, String> {
    if !filter_type.eq_ignore_ascii_case("NAME") {
        return Err(format!(
            "PatientManager only supports NAME filters; received type '{filter_type}'"
        ));
    }

    match column_label.trim().to_ascii_lowercase().as_str() {
        "first_name" | "last_name" | "primary_hospital_id" | "date_of_birth" | "sex" =>
            Ok(FilterValueType::Static(column_label)),
        _ => Err(format!("Unsupported PatientManager filter column: {column_label}")),
    }
}

fn build_condition(
    raw: Option<&str>,
    filter_value_type: FilterValueType<'_>,
    function: &str
) -> Result<serde_json::Value, String> {
    let (operator, pattern) = parse_filter_function(function)
        .ok_or_else(|| format!("Invalid filter function: {function}"))?;

    let value = if pattern.is_empty() {
        None
    } else {
        let raw = raw.ok_or_else(|| format!("Missing filter value for function '{function}'"))?;
        Some(pattern.replace("{}", raw))
    };

    Ok(json!({
        "jsonKey": filter_value_type.json_key(),
        "operator": operator,
        "value": value,
    }))
}

fn compile_conditions(
    expression: &str,
    filter_value_type: FilterValueType<'_>
) -> Result<FilterConditions, String> {
    let parts = expression.split('+').collect::<Vec<_>>();
    let mut cursor = 0usize;
    let mut conditions = Vec::new();
    let mut logic: Option<String> = None;

    while cursor < parts.len() {
        let function = parts
            .get(cursor)
            .ok_or_else(|| "Missing filter function".to_owned())?;
        let is_unary = matches!(
            function.trim().to_ascii_uppercase().as_str(),
            "BLANK" | "NOTBLANK"
        );

        // BLANK and NOTBLANK are unary filter functions. They intentionally
        // consume no value token; the following token, when present, is the
        // logical conjunction (AND/OR) between conditions.
        let raw = if is_unary {
            None
        } else {
            Some(
                *parts
                    .get(cursor + 1)
                    .ok_or_else(|| format!("Missing filter value for function '{function}'"))?
            )
        };

        conditions.push(build_condition(raw, filter_value_type, function)?);
        cursor += if is_unary { 1 } else { 2 };

        if cursor < parts.len() {
            let conjunction = parts
                .get(cursor)
                .ok_or_else(|| "Missing conjunction".to_owned())?;
            let normalized = conjunction.trim().to_ascii_uppercase();
            if normalized != "AND" && normalized != "OR" {
                return Err(format!("Invalid logical conjunction: {conjunction}"));
            }
            if let Some(existing) = logic.as_ref() {
                if existing != &normalized {
                    return Err(
                        "Mixed AND/OR conjunctions within one PatientManager filter expression are not supported"
                            .to_owned()
                    );
                }
            } else {
                logic = Some(normalized);
            }
            cursor += 1;
        }
    }

    if conditions.is_empty() {
        return Err("No filter conditions detected".to_owned());
    }

    Ok(FilterConditions { conditions, logic })
}

fn build_filter_group(
    index: usize,
    column: &Common::Database::Filter::FilterQuery::Column,
    conjunctions: Option<&[String]>
) -> Result<serde_json::Value, String> {
    let filter_value_type = resolve_filter_value_type(
        &column.type_field,
        &column.pivot,
        &column.table
    )?;
    let compiled = compile_conditions(&column.expression, filter_value_type)?;

    let join_logic = if index == 0 {
        None
    } else {
        let value = conjunctions
            .and_then(|items| items.get(index - 1))
            .map(|value| value.trim().to_ascii_uppercase())
            .unwrap_or_else(|| "AND".to_owned());
        if value != "AND" && value != "OR" {
            return Err(format!("Invalid column conjunction: {value}"));
        }
        Some(value)
    };

    Ok(json!({
        "columnLabel": "STATIC",
        "logic": compiled.logic,
        "joinLogic": join_logic,
        "conditions": compiled.conditions,
    }))
}

pub(crate) fn build_filter_conditions(
    root: &Common::Database::Filter::FilterQuery::FilterRoot
) -> Result<String, String> {
    let Some(filtering) = root.tablefilterquery.properties.filtering.as_ref() else {
        return Ok("[]".to_owned());
    };

    let conjunctions = filtering.conjunctions.as_deref();
    let mut groups = Vec::with_capacity(filtering.columns.len());

    for (index, column) in filtering.columns.iter().enumerate() {
        groups.push(build_filter_group(index, column, conjunctions)?.to_string());
    }

    Ok(format!("[{}]", groups.join(",")))
}

fn resolve_sort_column(column: &str) -> Option<&'static str> {
    match column.trim().to_ascii_lowercase().as_str() {
        "id" => Some("Id"),
        "createdby" | "created_by" => Some("createdBy"),
        "primary_hospital_id" => Some("primary_hospital_id"),
        "first_name" => Some("first_name"),
        "last_name" => Some("last_name"),
        "date_of_birth" => Some("date_of_birth"),
        "sex" => Some("sex"),
        _ => None,
    }
}

fn build_sorting(root: &Common::Database::Filter::FilterQuery::FilterRoot) -> String {
    let fallback = "ORDER BY final.Id";

    let Some(sorting) = root.tablefilterquery.properties.sorting.as_ref() else {
        return fallback.to_owned();
    };

    let Some(column) = resolve_sort_column(&sorting.column) else {
        return fallback.to_owned();
    };

    let direction = match sorting.order.trim().to_ascii_uppercase().as_str() {
        "ASC" => "ASC",
        "DESC" => "DESC",
        _ => {
            return fallback.to_owned();
        }
    };

    format!("ORDER BY final.{} {}", column, direction)
}

fn build_pagination(root: &Common::Database::Filter::FilterQuery::FilterRoot) -> String {
    let mut pagination = String::new();

    if let Some(start) = root.tablefilterquery.properties.startrow.as_ref() {
        pagination.push_str(&format!("OFFSET {} ROWS\n", start.minimum));
    }

    if let Some(end) = root.tablefilterquery.properties.endrow.as_ref() {
        pagination.push_str(&format!("FETCH NEXT {} ROWS ONLY", end.maximum));
    }

    pagination
}

fn build_patient_sql(filter_uri: &str, user_ids: &[Uuid]) -> Result<(String, String), String> {
    if user_ids.is_empty() {
        return Err("No database users detected for patient visibility".to_owned());
    }

    let table = get_url_query_value_by_key(filter_uri, TABLE_QUERY_KEY).ok_or_else(||
        "Table name is missing for this operation".to_owned()
    )?;
    if !table.eq_ignore_ascii_case(PATIENT_TABLE) {
        return Err("'patients' table only is supported for this operation".to_owned());
    }

    let root = parse_filter_root(filter_uri)?;
    let filter_json = build_filter_conditions(&root)?;
    let user_id_list = user_ids
        .iter()
        .map(|id| format!("'{}'", id))
        .collect::<Vec<_>>()
        .join(",");

    let statement = read_sql_asset::<SqlAssets>(PATIENT_LIST_SQL).ok_or_else(||
        format!("PatientManager SQL asset '{PATIENT_LIST_SQL}' is missing")
    )?;

    // Filter JSON is supplied as a bound SQL parameter rather than interpolated into the
    // statement. This keeps quotes and other SQL metacharacters in user-provided filter values
    // data, not executable SQL.
    let sql = statement
        .replace("{{ordering}}", "{ordering}")
        .replace("{{rowlimitation}}", "{rowlimitation}")
        .replace("{}", &user_id_list)
        .replace("{ordering}", &build_sorting(&root))
        .replace("{rowlimitation}", &build_pagination(&root));

    Ok((sql, filter_json))
}

impl PatientListSource for MolgenPatientSource {
    fn get_patient_list(
        &self,
        _user_id: &str,
        request: &GetPatientListRequest
    ) -> Result<Vec<PatientCore>, String> {
        let user_ids = load_user_ids()?;
        let patient_query = build_patient_query(&request.filter_uri, &user_ids)?;
        let patient_result = execute_query(patient_query, "patient list")?;

        if patient_result.rows.is_empty() {
            return Ok(Vec::new());
        }

        let patient_ids = patient_result.rows
            .iter()
            .map(|row| required_uuid(row, "Id"))
            .collect::<Result<Vec<_>, _>>()?;
        let identifiers = load_identifiers(&patient_ids)?;

        patient_result.rows
            .iter()
            .map(|row| map_patient_row(row, &identifiers))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use super::*;
    use Common::Database::Filter::FilterQuery::{
        Column,
        FilterRoot,
        Filtering,
        Properties,
        Sorting,
        Tablefilterquery,
    };
    use DatabaseContracts::DatabaseColumn;

    fn root() -> FilterRoot {
        FilterRoot {
            tablefilterquery: Tablefilterquery {
                type_field: "TABLE".to_owned(),
                properties: Properties {
                    filtering: Some(Filtering {
                        type_field: "FILTERING".to_owned(),
                        description: "patient filter".to_owned(),
                        conjunctions: None,
                        columns: vec![Column {
                            type_field: "NAME".to_owned(),
                            table: "STR".to_owned(),
                            pivot: "first_name".to_owned(),
                            expression: "EQUALS+Jane".to_owned(),
                        }],
                    }),
                    sorting: Some(Sorting {
                        type_field: "NAME".to_owned(),
                        column: "first_name".to_owned(),
                        order: "ASC".to_owned(),
                    }),
                    ..Default::default()
                },
                required: Vec::new(),
            },
        }
    }

    #[test]
    fn quick_search_conjunctions_are_stored_between_column_groups() {
        let mut root = root();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(),
            description: "patient quick search".to_owned(),
            conjunctions: Some(vec!["OR".to_owned(), "OR".to_owned()]),
            columns: vec![
                Column {
                    type_field: "NAME".to_owned(),
                    table: "patients".to_owned(),
                    pivot: "first_name".to_owned(),
                    expression: "contains+andrea".to_owned(),
                },
                Column {
                    type_field: "NAME".to_owned(),
                    table: "patients".to_owned(),
                    pivot: "last_name".to_owned(),
                    expression: "contains+andrea".to_owned(),
                },
                Column {
                    type_field: "NAME".to_owned(),
                    table: "patients".to_owned(),
                    pivot: "primary_hospital_id".to_owned(),
                    expression: "contains+andrea".to_owned(),
                },
            ],
        });

        let json: serde_json::Value = serde_json::from_str(
            &build_filter_conditions(&root).expect("quick search filter should compile")
        ).expect("filter JSON should be valid");

        assert_eq!(json.as_array().unwrap().len(), 3);
        assert_eq!(json[0]["joinLogic"], serde_json::Value::Null);
        assert_eq!(json[1]["joinLogic"], "OR");
        assert_eq!(json[2]["joinLogic"], "OR");
        assert_eq!(json[0]["logic"], serde_json::Value::Null);
        assert_eq!(json[1]["logic"], serde_json::Value::Null);
        assert_eq!(json[2]["logic"], serde_json::Value::Null);
        assert_eq!(json[0]["conditions"][0]["jsonKey"], "first_name");
        assert_eq!(json[0]["conditions"][0]["operator"], "LIKE");
        assert_eq!(json[0]["conditions"][0]["value"], "%andrea%");
    }

    #[test]
    fn multiple_conditions_use_expression_logic_inside_one_column_group() {
        let mut root = root();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(),
            description: "internal filter logic".to_owned(),
            conjunctions: Some(vec!["OR".to_owned()]),
            columns: vec![
                Column {
                    type_field: "NAME".to_owned(),
                    table: "patients".to_owned(),
                    pivot: "first_name".to_owned(),
                    expression: "contains+Ann+OR+equals+Jane".to_owned(),
                },
                Column {
                    type_field: "NAME".to_owned(),
                    table: "patients".to_owned(),
                    pivot: "last_name".to_owned(),
                    expression: "startswith+Do".to_owned(),
                },
            ],
        });

        let json: serde_json::Value = serde_json::from_str(
            &build_filter_conditions(&root).expect("filter should compile")
        ).expect("filter JSON should be valid");

        assert_eq!(json[0]["logic"], "OR");
        assert_eq!(json[0]["joinLogic"], serde_json::Value::Null);
        assert_eq!(json[1]["logic"], serde_json::Value::Null);
        assert_eq!(json[1]["joinLogic"], "OR");
        assert_eq!(json[0]["conditions"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn patient_manager_rejects_id_filters() {
        let mut root = root();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(),
            description: "unsupported ID filter".to_owned(),
            conjunctions: None,
            columns: vec![Column {
                type_field: "ID".to_owned(),
                table: "BOOL".to_owned(),
                pivot: "447481bc-47f6-417a-b130-6bfe2d5ca0a4".to_owned(),
                expression: "true".to_owned(),
            }],
        });

        let error = build_filter_conditions(&root)
            .expect_err("PatientManager does not support ID filters");
        assert!(error.contains("only supports NAME filters"));
    }

    #[test]
    fn patient_manager_rejects_unsupported_name_columns() {
        let mut root = root();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(),
            description: "unsupported NAME column".to_owned(),
            conjunctions: None,
            columns: vec![Column {
                type_field: "NAME".to_owned(),
                table: "patients".to_owned(),
                pivot: "identifier".to_owned(),
                expression: "contains+abc".to_owned(),
            }],
        });

        let error = build_filter_conditions(&root)
            .expect_err("unsupported NAME columns must be rejected");
        assert!(error.contains("Unsupported PatientManager filter column"));
    }

    #[test]
    fn mixed_internal_and_or_logic_is_rejected() {
        let mut root = root();
        root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(),
            description: "mixed expression logic".to_owned(),
            conjunctions: None,
            columns: vec![Column {
                type_field: "NAME".to_owned(),
                table: "patients".to_owned(),
                pivot: "first_name".to_owned(),
                expression: "contains+Ann+OR+equals+Jane+AND+startswith+J".to_owned(),
            }],
        });

        let error = build_filter_conditions(&root)
            .expect_err("mixed internal logic must be rejected");
        assert!(error.contains("Mixed AND/OR conjunctions"));
    }

    #[test]
    fn blank_filter_is_compiled_as_unary_is_null_condition() {
        let mut test_root = root();
        test_root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(), description: "blank patient filter".to_owned(), conjunctions: None,
            columns: vec![Column { type_field: "NAME".to_owned(), table: "patients".to_owned(), pivot: "first_name".to_owned(), expression: "BLANK".to_owned() }],
        });
        let json: serde_json::Value = serde_json::from_str(&build_filter_conditions(&test_root).expect("BLANK filter should compile")).unwrap();
        assert_eq!(json[0]["conditions"][0]["operator"], "IS NULL");
        assert_eq!(json[0]["conditions"][0]["value"], serde_json::Value::Null);
    }

    #[test]
    fn notblank_filter_is_compiled_as_unary_is_not_null_condition() {
        let mut test_root = root();
        test_root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(), description: "notblank patient filter".to_owned(), conjunctions: None,
            columns: vec![Column { type_field: "NAME".to_owned(), table: "patients".to_owned(), pivot: "last_name".to_owned(), expression: "NOTBLANK".to_owned() }],
        });
        let json: serde_json::Value = serde_json::from_str(&build_filter_conditions(&test_root).expect("NOTBLANK filter should compile")).unwrap();
        assert_eq!(json[0]["conditions"][0]["operator"], "IS NOT NULL");
        assert_eq!(json[0]["conditions"][0]["value"], serde_json::Value::Null);
    }

    #[test]
    fn unary_blank_and_notblank_conditions_support_and_logic() {
        let mut test_root = root();
        test_root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(), description: "unary AND patient filter".to_owned(), conjunctions: None,
            columns: vec![Column { type_field: "NAME".to_owned(), table: "patients".to_owned(), pivot: "first_name".to_owned(), expression: "BLANK+AND+NOTBLANK".to_owned() }],
        });
        let json: serde_json::Value = serde_json::from_str(&build_filter_conditions(&test_root).expect("unary AND filter should compile")).unwrap();
        assert_eq!(json[0]["logic"], "AND");
        assert_eq!(json[0]["conditions"].as_array().unwrap().len(), 2);
        assert_eq!(json[0]["conditions"][0]["operator"], "IS NULL");
        assert_eq!(json[0]["conditions"][1]["operator"], "IS NOT NULL");
        assert_eq!(json[0]["conditions"][0]["value"], serde_json::Value::Null);
        assert_eq!(json[0]["conditions"][1]["value"], serde_json::Value::Null);
    }

    #[test]
    fn unary_blank_and_notblank_conditions_support_or_logic() {
        let mut test_root = root();
        test_root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(), description: "unary OR patient filter".to_owned(), conjunctions: None,
            columns: vec![Column { type_field: "NAME".to_owned(), table: "patients".to_owned(), pivot: "first_name".to_owned(), expression: "BLANK+OR+NOTBLANK".to_owned() }],
        });
        let json: serde_json::Value = serde_json::from_str(&build_filter_conditions(&test_root).expect("unary OR filter should compile")).unwrap();
        assert_eq!(json[0]["logic"], "OR");
        assert_eq!(json[0]["conditions"].as_array().unwrap().len(), 2);
        assert_eq!(json[0]["conditions"][0]["operator"], "IS NULL");
        assert_eq!(json[0]["conditions"][1]["operator"], "IS NOT NULL");
    }

    #[test]
    fn maps_sex_like_the_legacy_patient_list() {
        assert_eq!(map_sex("F"), Sex::Female);
        assert_eq!(map_sex("maennlich"), Sex::Male);
        assert_eq!(map_sex("something-else"), Sex::Unknown);
    }

    #[test]
    fn builds_legacy_compatible_static_filter_json() {
        let filters = build_filter_conditions(&root()).expect("filter JSON should be generated");
        assert!(filters.contains("\"columnLabel\":\"STATIC\""));
        assert!(filters.contains("\"jsonKey\":\"first_name\""));
        assert!(filters.contains("\"operator\":\"=\""));
        assert!(filters.contains("\"value\":\"Jane\""));
    }

    #[test]
    fn filter_parameter_is_always_a_valid_json_array() {
        let filtered = build_filter_conditions(&root()).expect("filter JSON should be generated");
        let filtered_json: serde_json::Value = serde_json::from_str(&filtered)
            .expect("filtered patient JSON must be valid");
        assert!(filtered_json.is_array());

        let unfiltered = build_filter_conditions(&FilterRoot::default())
            .expect("unfiltered patient JSON should be generated");
        assert_eq!(unfiltered, "[]");
    }

    #[test]
    fn patient_query_accepts_a_missing_filter_like_the_legacy_flow() {
        let patient_id = "33333333-3333-3333-3333-333333333333".parse().unwrap();
        let query = build_patient_query("table=patients", &[patient_id]).expect(
            "patient list without a filter should be valid"
        );

        assert!(query.statement.contains("33333333-3333-3333-3333-333333333333"));
        assert!(query.statement.contains("ORDER BY final.Id"));
        assert!(query.statement.contains("DECLARE @filterJson NVARCHAR(MAX) = @p1;"));
        assert_eq!(
            query.parameters,
            vec![DatabaseParameter::new(DatabaseValue::Text("[]".to_owned()))]
        );
    }

    #[test]
    fn patient_query_rejects_an_invalid_present_filter() {
        let patient_id = "44444444-4444-4444-4444-444444444444".parse().unwrap();
        let error = build_patient_query(
            "table=patients&filter=not-valid-base64",
            &[patient_id]
        ).expect_err("an invalid explicit filter must fail");

        assert_eq!(error, "Filter query is not valid base64");
    }

    #[test]
    fn sorting_and_pagination_match_the_legacy_placeholders() {
        let mut test_root = root();
        test_root.tablefilterquery.properties.startrow = Some(
            Common::Database::Filter::FilterQuery::Startrow {
                type_field: "NUMBER".to_owned(),
                description: String::new(),
                minimum: 3,
            }
        );
        test_root.tablefilterquery.properties.endrow = Some(
            Common::Database::Filter::FilterQuery::Endrow {
                type_field: "NUMBER".to_owned(),
                description: String::new(),
                maximum: 7,
            }
        );

        assert_eq!(build_sorting(&test_root), "ORDER BY final.first_name ASC");
        assert_eq!(build_pagination(&test_root), "OFFSET 3 ROWS\nFETCH NEXT 7 ROWS ONLY");
    }

    #[test]
    fn filter_values_are_bound_parameters_and_never_interpolated_into_sql() {
        let mut malicious_root = root();
        malicious_root.tablefilterquery.properties.filtering = Some(Filtering {
            type_field: "FILTERING".to_owned(),
            description: "SQL injection regression".to_owned(),
            conjunctions: None,
            columns: vec![Column {
                type_field: "NAME".to_owned(),
                table: "STR".to_owned(),
                pivot: "first_name".to_owned(),
                expression: "EQUALS+Jane'); DROP TABLE patients;--".to_owned(),
            }],
        });

        let encoded = base64::engine::general_purpose::STANDARD.encode(
            serde_json::to_vec(&malicious_root).expect("filter root should serialize")
        );
        let query = build_patient_query(
            &format!("table=patients&filter={encoded}"),
            &[Uuid::nil()]
        ).expect("malicious filter should remain valid input data");

        assert!(query.statement.contains("DECLARE @filterJson NVARCHAR(MAX) = @p1;"));
        assert!(!query.statement.contains("DROP TABLE patients"));
        assert_eq!(query.parameters.len(), 1);
        assert!(matches!(
            &query.parameters[0].value,
            DatabaseValue::Text(value) if value.contains("DROP TABLE patients")
        ));
    }

    #[test]
    fn unsupported_sorting_columns_fall_back_to_a_safe_fixed_column() {
        let mut malicious_root = root();
        malicious_root.tablefilterquery.properties.sorting = Some(Sorting {
            type_field: "NAME".to_owned(),
            column: "first_name] DESC; DROP TABLE patients;--".to_owned(),
            order: "ASC".to_owned(),
        });

        assert_eq!(build_sorting(&malicious_root), "ORDER BY final.Id");
    }

    #[test]
    fn user_scope_query_matches_legacy_user_id_collection() {
        let query = build_user_ids_query();

        assert_eq!(query.statement, "SELECT DISTINCT id FROM users");
        assert_eq!(query.parameters, Vec::<DatabaseParameter>::new());
        assert_eq!(query.columns, vec![ResultColumn::new("id", DatabaseType::Uuid)]);
    }

    #[test]
    fn patient_row_mapping_preserves_empty_birth_date_for_null() {
        let patient_id = "22222222-2222-2222-2222-222222222222".parse().unwrap();
        let row = DatabaseRow {
            columns: vec![
                DatabaseColumn {
                    name: "Id".to_owned(),
                    value: DatabaseValue::Uuid(patient_id),
                },
                DatabaseColumn {
                    name: "primary_hospital_id".to_owned(),
                    value: DatabaseValue::Text("H-002".to_owned()),
                },
                DatabaseColumn {
                    name: "first_name".to_owned(),
                    value: DatabaseValue::Text("Sam".to_owned()),
                },
                DatabaseColumn {
                    name: "last_name".to_owned(),
                    value: DatabaseValue::Text("Unknown".to_owned()),
                },
                DatabaseColumn {
                    name: "date_of_birth".to_owned(),
                    value: DatabaseValue::Null(DatabaseType::Date),
                },
                DatabaseColumn {
                    name: "sex".to_owned(),
                    value: DatabaseValue::Text("other".to_owned()),
                }
            ],
        };

        let patient = map_patient_row(&row, &BTreeMap::new()).expect("patient should map");

        assert_eq!(patient.date_of_birth, json!(""));
        assert_eq!(patient.sex, Sex::Unknown);
        assert_eq!(patient.identifiers, None);
    }

    #[test]
    fn patient_row_mapping_preserves_legacy_domain_values() {
        let patient_id = "11111111-1111-1111-1111-111111111111".parse().unwrap();
        let identifier_type = "case".to_owned();
        let identifier_value = "ABC-123".to_owned();

        let row = DatabaseRow {
            columns: vec![
                DatabaseColumn {
                    name: "Id".to_owned(),
                    value: DatabaseValue::Uuid(patient_id),
                },
                DatabaseColumn {
                    name: "primary_hospital_id".to_owned(),
                    value: DatabaseValue::Text("H-001".to_owned()),
                },
                DatabaseColumn {
                    name: "first_name".to_owned(),
                    value: DatabaseValue::Text("Jane".to_owned()),
                },
                DatabaseColumn {
                    name: "last_name".to_owned(),
                    value: DatabaseValue::Text("Doe".to_owned()),
                },
                DatabaseColumn {
                    name: "date_of_birth".to_owned(),
                    value: DatabaseValue::Date(
                        chrono::NaiveDate::from_ymd_opt(1990, 1, 2).unwrap()
                    ),
                },
                DatabaseColumn {
                    name: "sex".to_owned(),
                    value: DatabaseValue::Text("f".to_owned()),
                }
            ],
        };

        let mut identifier_map = BTreeMap::new();
        identifier_map.insert(
            patient_id,
            vec![Identifier {
                identifierType: identifier_type.clone(),
                value: Some(identifier_value.clone()),
            }]
        );

        let patient = map_patient_row(&row, &identifier_map).expect("patient should map");

        assert_eq!(patient.id.as_deref(), Some("11111111-1111-1111-1111-111111111111"));
        assert_eq!(patient.first_name, "Jane");
        assert_eq!(patient.last_name, "Doe");
        assert_eq!(patient.primary_hospital_id, "H-001");
        assert_eq!(patient.date_of_birth, json!("1990-01-02"));
        assert_eq!(patient.sex, Sex::Female);
        assert_eq!(
            patient.identifiers,
            Some(
                vec![Identifier {
                    identifierType: identifier_type,
                    value: Some(identifier_value),
                }]
            )
        );
    }

    #[test]
    fn identifier_query_uses_uuid_result_columns() {
        let patient_id = "11111111-1111-1111-1111-111111111111".parse().unwrap();
        let query = build_identifier_query(&[patient_id]).expect("identifier query should build");

        assert_eq!(query.columns[0], ResultColumn::new("id", DatabaseType::Uuid));
        assert!(query.statement.contains("11111111-1111-1111-1111-111111111111"));
    }
}
