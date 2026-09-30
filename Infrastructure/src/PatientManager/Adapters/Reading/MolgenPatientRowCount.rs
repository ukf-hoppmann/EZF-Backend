//! MolgenDB adapter for the PatientManager patient-row-count source port.
//!
//! The SQL remains a database adapter concern. The adapter communicates with MolgenDB only
//! through `DatabaseContracts` and reuses the PatientManager's neutral patient-filter compiler.

use super::Molgen::{ build_filter_conditions, load_user_ids, parse_filter_root };
use UseCases::PatientManager::Application::patient_row_count::{
    GetPatientRowCountRequest,
    PatientRowCountSource,
};
use Common::{ Database::read_sql_asset, Net::get_url_query_value_by_key };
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

const PATIENT_TABLE: &str = "patients";
const TABLE_QUERY_KEY: &str = "table";
const PATIENT_ROW_COUNT_SQL: &str = "patientRowCountResultData.sql";

#[derive(RustEmbed)]
#[folder = "src/PatientManager/sql/"]
struct SqlAssets;

fn build_patient_row_count_sql(
    filter_uri: &str,
    user_ids: &[uuid::Uuid]
) -> Result<(String, String), String> {
    if !filter_uri.trim().is_empty() {
        let table = get_url_query_value_by_key(filter_uri, TABLE_QUERY_KEY).ok_or_else(||
            "Table name is missing for this operation".to_owned()
        )?;
        if !table.eq_ignore_ascii_case(PATIENT_TABLE) {
            return Err("'patients' table only is supported for this operation".to_owned());
        }
    }

    if user_ids.is_empty() {
        return Err("No database users detected for patient visibility".to_owned());
    }

    let root = parse_filter_root(filter_uri)?;
    let filter_json = build_filter_conditions(&root)?;
    let user_id_list = user_ids
        .iter()
        .map(|id| format!("'{}'", id))
        .collect::<Vec<_>>()
        .join(",");

    let statement = read_sql_asset::<SqlAssets>(PATIENT_ROW_COUNT_SQL).ok_or_else(||
        format!("PatientManager SQL asset '{PATIENT_ROW_COUNT_SQL}' is missing")
    )?;

    // Filter JSON is supplied as a bound SQL parameter rather than interpolated into the
    // statement. This keeps quotes and other SQL metacharacters in filter values data.
    let sql = statement.replace("{}", &user_id_list);

    Ok((sql, filter_json))
}

fn build_patient_row_count_query(
    filter_uri: &str,
    user_ids: &[uuid::Uuid]
) -> Result<QueryRequest, String> {
    let (statement, filter_json) = build_patient_row_count_sql(filter_uri, user_ids)?;

    Ok(QueryRequest {
        statement,
        parameters: vec![DatabaseParameter::new(DatabaseValue::Text(filter_json))],
        columns: vec![ResultColumn::new("totalCount", DatabaseType::I32)],
    })
}

fn map_result(result_set: ResultSet) -> Result<u32, String> {
    let row = result_set.rows
        .first()
        .ok_or_else(|| "patient row count query returned no row".to_owned())?;

    match row.get("totalCount") {
        Some(DatabaseValue::I32(value)) => {
            u32::try_from(*value).map_err(|_|
                format!("invalid negative patient row count '{value}'")
            )
        }
        Some(DatabaseValue::Null(_)) =>
            Err("patient row count column 'totalCount' is NULL".to_owned()),
        Some(_) => Err("patient row count column 'totalCount' has an unexpected type".to_owned()),
        None => Err("patient row count column 'totalCount' is missing".to_owned()),
    }
}

#[derive(Debug, Default)]
pub(crate) struct MolgenPatientRowCountSource;

impl PatientRowCountSource for MolgenPatientRowCountSource {
    fn get_patient_row_count(
        &self,
        _user_id: &str,
        request: &GetPatientRowCountRequest
    ) -> Result<u32, String> {
        let user_ids = load_user_ids()?;
        let query = build_patient_row_count_query(&request.filter_uri, &user_ids)?;
        map_result(
            crate::Datasource::DatabaseExecutor::execute_query(
                DatabaseRequest::Query(query),
                "patient row count"
            )?
        )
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
        Tablefilterquery,
    };
    use DatabaseContracts::{ DatabaseColumn, DatabaseRow };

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
                    ..Default::default()
                },
                required: Vec::new(),
            },
        }
    }

    #[test]
    fn count_query_accepts_the_unfiltered_patient_table_contract() {
        let patient_id = "11111111-1111-1111-1111-111111111111".parse().unwrap();
        let query = build_patient_row_count_query("table=patients", &[patient_id]).expect(
            "patient count without a filter should be valid"
        );

        assert!(query.statement.contains("11111111-1111-1111-1111-111111111111"));
        assert!(query.statement.contains("DECLARE @filterJson NVARCHAR(MAX) = @p1;"));
        assert_eq!(
            query.parameters,
            vec![DatabaseParameter::new(DatabaseValue::Text("[]".to_owned()))]
        );
        assert_eq!(query.columns, vec![ResultColumn::new("totalCount", DatabaseType::I32)]);
    }

    #[test]
    fn count_query_accepts_no_query_like_the_legacy_api() {
        let patient_id = "22222222-2222-2222-2222-222222222222".parse().unwrap();
        let query = build_patient_row_count_query("", &[patient_id]).expect(
            "an omitted table query should stay compatible with the legacy API"
        );

        assert!(query.statement.contains("22222222-2222-2222-2222-222222222222"));
        assert!(query.statement.contains("DECLARE @filterJson NVARCHAR(MAX) = @p1;"));
        assert_eq!(
            query.parameters,
            vec![DatabaseParameter::new(DatabaseValue::Text("[]".to_owned()))]
        );
    }

    #[test]
    fn invalid_present_filter_is_rejected() {
        let patient_id = "33333333-3333-3333-3333-333333333333".parse().unwrap();
        let error = build_patient_row_count_query(
            "table=patients&filter=not-valid-base64",
            &[patient_id]
        ).expect_err("Filter query JSON is invalid");

        assert_eq!(error, "Filter query JSON is invalid");
    }

    #[test]
    fn count_filter_values_are_bound_parameters_and_never_interpolated_into_sql() {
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
        let query = build_patient_row_count_query(
            &format!("table=patients&filter={encoded}"),
            &[uuid::Uuid::nil()]
        ).expect("malicious filter should remain valid input data");

        assert!(query.statement.contains("DECLARE @filterJson NVARCHAR(MAX) = @p1;"));
        assert!(!query.statement.contains("DROP TABLE patients"));
        assert_eq!(query.parameters.len(), 1);
        assert!(
            matches!(
            &query.parameters[0].value,
            DatabaseValue::Text(value) if value.contains("DROP TABLE patients")
        )
        );
    }

    #[test]
    fn unsupported_table_is_rejected() {
        let patient_id = "44444444-4444-4444-4444-444444444444".parse().unwrap();
        let error = build_patient_row_count_query("table=users", &[patient_id]).expect_err(
            "only the patients table is supported"
        );

        assert_eq!(error, "'patients' table only is supported for this operation");
    }

    #[test]
    fn filtered_count_contains_the_same_filter_contract_as_patient_list() {
        let filters = build_filter_conditions(&root()).expect("patient filter should compile");

        assert!(filters.contains("\"columnLabel\":\"STATIC\""));
        assert!(filters.contains("\"jsonKey\":\"first_name\""));
        assert!(filters.contains("\"value\":\"Jane\""));
    }

    #[test]
    fn count_query_preserves_cross_column_or_for_quick_search() {
        let mut quick_search = root();
        quick_search.tablefilterquery.properties.filtering = Some(Filtering {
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
                }
            ],
        });

        let patient_id = "55555555-5555-5555-5555-555555555555".parse().unwrap();
        let encoded = base64::engine::general_purpose::STANDARD.encode(
            serde_json::to_vec(&quick_search).expect("filter root should serialize")
        );
        let query = build_patient_row_count_query(
            &format!("table=patients&filter={encoded}"),
            &[patient_id]
        ).expect("quick search count query should build");

        let DatabaseValue::Text(filter_json) = &query.parameters[0].value else {
            panic!("filter parameter must be text JSON");
        };
        let json: serde_json::Value = serde_json
            ::from_str(filter_json)
            .expect("filter JSON should be valid");
        assert_eq!(json[0]["joinLogic"], serde_json::Value::Null);
        assert_eq!(json[1]["joinLogic"], "OR");
        assert_eq!(json[2]["joinLogic"], "OR");
    }

    #[test]
    fn result_maps_typed_count_and_rejects_invalid_results() {
        let row = DatabaseRow {
            columns: vec![DatabaseColumn {
                name: "totalCount".to_owned(),
                value: DatabaseValue::I32(7),
            }],
        };
        assert_eq!(map_result(ResultSet { rows: vec![row] }).unwrap(), 7);

        let empty = map_result(ResultSet::default()).expect_err("missing row must fail");
        assert_eq!(empty, "patient row count query returned no row");

        let null = map_result(ResultSet {
            rows: vec![DatabaseRow {
                columns: vec![DatabaseColumn {
                    name: "totalCount".to_owned(),
                    value: DatabaseValue::Null(DatabaseType::I32),
                }],
            }],
        }).expect_err("NULL count must fail");
        assert_eq!(null, "patient row count column 'totalCount' is NULL");
    }
}
