//! Molgen adapter for exporting datasets through neutral database contracts.

use crate::{
    Adapters::Reading::{ Molgen::MolgenProcessSource, MolgenFormTree::nest_child_forms },
    Application::dataset_export::{ DatasetExportSource, ExportDatasetRequest },
};
use crate::Support::read_sql_asset;
use DatabaseContracts::{
    DatabaseParameter,
    DatabaseRequest,
    DatabaseRow,
    DatabaseType,
    DatabaseValue,
    QueryRequest,
    ResultColumn,
    ResultSet,
};
use rust_embed::RustEmbed;
use serde_json::Value;
use std::fs;
use uuid::Uuid;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const DATASET_EXPORT_QUERY: &str = "datasets_export.sql";

fn execute_query(request: QueryRequest) -> Result<ResultSet, String> {
    PluginContracts::ApiContract::execute_database_query(
        DatabaseRequest::Query(request),
        "dataset export"
    )
}

fn build_query(user_id: &str, template: bool) -> Result<QueryRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(DATASET_EXPORT_QUERY).ok_or_else(||
        format!("ProcessTracker SQL asset '{DATASET_EXPORT_QUERY}' is missing")
    )?;
    Ok(QueryRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Text(user_id.to_owned())),
            DatabaseParameter::new(DatabaseValue::Bool(template))
        ],
        columns: vec![
            ResultColumn::new("patient_id", DatabaseType::Uuid),
            ResultColumn::new("primary_hospital_id", DatabaseType::Text),
            ResultColumn::new("process_value_id", DatabaseType::Uuid),
            ResultColumn::new("dataset_json", DatabaseType::Text)
        ],
    })
}

fn required_text(row: &DatabaseRow, name: &str) -> Result<String, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(value.clone()),
        Some(DatabaseValue::Null(_)) => Err(format!("dataset-export column '{name}' is NULL")),
        Some(_) => Err(format!("dataset-export column '{name}' has an unexpected type")),
        None => Err(format!("dataset-export column '{name}' is missing")),
    }
}

fn required_uuid(row: &DatabaseRow, name: &str) -> Result<Uuid, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("dataset-export column '{name}' is NULL")),
        Some(_) => Err(format!("dataset-export column '{name}' has an unexpected type")),
        None => Err(format!("dataset-export column '{name}' is missing")),
    }
}

fn normalize_field_values(dataset: &mut Value) {
    let Some(forms) = dataset.pointer_mut("/process/forms").and_then(Value::as_array_mut) else {
        return;
    };
    for form in forms {
        let Some(fields) = form.get_mut("form_fields").and_then(Value::as_array_mut) else {
            continue;
        };
        for field in fields {
            let kind = field
                .get("field_type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_ascii_uppercase();
            let Some(value) = field.get_mut("field_value") else {
                continue;
            };
            if value.is_null() {
                continue;
            }
            let Some(text) = value.as_str() else {
                continue;
            };
            match kind.as_str() {
                "BOOL" => if let Ok(parsed) = text.parse::<bool>() {
                    *value = Value::Bool(parsed);
                }
                "INTEGER" => if let Ok(parsed) = text.parse::<i64>() {
                    *value = Value::Number(parsed.into());
                }
                "FLOAT" => if let Ok(parsed) = text.parse::<f64>() {
                    if let Some(number) = serde_json::Number::from_f64(parsed) {
                        *value = Value::Number(number);
                    }
                }
                _ => {}
            }
        }
    }
}

fn omit_null_field_option_attributes(value: &mut Value) {
    match value {
        Value::Object(object) => {
            if let Some(options) = object.get_mut("field_options").and_then(Value::as_array_mut) {
                for option in options {
                    if let Some(option_object) = option.as_object_mut() {
                        if option_object.get("attributes").is_some_and(Value::is_null) {
                            option_object.remove("attributes");
                        }
                    }
                }
            }

            for child in object.values_mut() {
                omit_null_field_option_attributes(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                omit_null_field_option_attributes(item);
            }
        }
        _ => {}
    }
}

fn remove_template_ids(dataset: &mut Value) {
    let Some(forms) = dataset.pointer_mut("/process/forms").and_then(Value::as_array_mut) else {
        return;
    };
    fn visit(form: &mut Value) {
        if let Some(object) = form.as_object_mut() {
            object.remove("form_id");
            object.remove("form_value_id");
            object.remove("parent_form_value_id");
            object.remove("child_form_value_id");
            object.remove("parent_field_id");
            object.remove("__root_form_value_id");
            object.remove("__parent_form_value_id");
            object.remove("__parent_field_id");
            if let Some(fields) = object.get_mut("form_fields").and_then(Value::as_array_mut) {
                for field in fields {
                    if let Some(field_object) = field.as_object_mut() {
                        field_object.remove("field_id");
                        if
                            let Some(children) = field_object
                                .get_mut("child_forms")
                                .and_then(Value::as_array_mut)
                        {
                            for child in children {
                                visit(child);
                            }
                        }
                    }
                }
            }
        }
    }
    for form in forms {
        visit(form);
    }
}

fn export_rows(
    result_set: ResultSet,
    path: &std::path::Path,
    template: bool
) -> Result<u64, String> {
    let mut count = 0u64;
    for row in &result_set.rows {
        let hospital_id = required_text(row, "primary_hospital_id")?;
        let process_value_id = required_uuid(row, "process_value_id")?;
        let json = required_text(row, "dataset_json")?;
        let mut dataset: Value = serde_json
            ::from_str(&json)
            .map_err(|error| format!("dataset-export returned invalid JSON: {error}"))?;
        normalize_field_values(&mut dataset);
        nest_child_forms(&mut dataset);
        // datasets_export uses INCLUDE_NULL_VALUES for legacy option fields;
        // keep the public optional-attributes contract by omitting null values.
        omit_null_field_option_attributes(&mut dataset);

        if template {
            remove_template_ids(&mut dataset);
        }

        let filename = path.join(format!("PATIENT<{hospital_id}>_{process_value_id}.json"));
        let serialized = serde_json
            ::to_string_pretty(&dataset)
            .map_err(|error| format!("dataset-export could not serialize JSON: {error}"))?;
        fs
            ::write(&filename, serialized)
            .map_err(|error| format!("could not write '{}': {error}", filename.display()))?;
        count += 1;
    }
    Ok(count)
}

impl DatasetExportSource for MolgenProcessSource {
    fn export_dataset(&self, user_id: &str, request: &ExportDatasetRequest) -> Result<u64, String> {
        export_rows(
            execute_query(build_query(user_id, request.template)?)?,
            std::path::Path::new(&request.path),
            request.template
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DatabaseContracts::DatabaseColumn;

    #[test]
    fn query_uses_typed_export_parameters_and_result_columns() {
        let query = build_query("user-1", false).expect("export SQL must be embedded");
        assert_eq!(query.parameters.len(), 2);
        assert_eq!(query.columns.len(), 4);
        assert!(matches!(&query.parameters[0].value, DatabaseValue::Text(_)));
        assert!(matches!(&query.parameters[1].value, DatabaseValue::Bool(false)));
    }

    #[test]
    fn enum_field_value_exports_the_saved_enum_option_id() {
        let query = build_query("user-1", false).expect("export SQL must be embedded");
        let enum_lookup = query.statement
            .split("OUTER APPLY (")
            .find(|block| block.contains("FROM enum_values AS value_row"))
            .expect("enum value lookup must be present")
            .split(") AS enum_value")
            .next()
            .expect("enum value lookup must be terminated");

        assert!(enum_lookup.contains("option_row.id AS enum_id"));
        assert!(enum_lookup.contains("option_row.id = value_row.enum_id"));
        assert!(enum_lookup.contains("option_row.field_id = field_definition.id"));
        assert!(enum_lookup.contains("value_row.form_value_id = selected_form_value.id"));
        assert!(enum_lookup.contains("value_row.active = 1"));
        assert!(enum_lookup.contains("option_row.active = 1"));
        assert!(query.statement.contains("fv.process_value_id = ft.process_value_id"));
        assert!(query.statement.contains("FROM field_option_attributes AS option_attribute"));
        assert!(query.statement.contains("option_attribute.field_option_id = field_option.id"));
        assert!(query.statement.contains("option_attribute.id AS id"));
        assert!(query.statement.contains("option_attribute.active AS active"));
        assert!(query.statement.contains("option_attribute.option_attribute AS attribute"));
        assert!(
            query.statement.contains("WHEN 'ENUM' THEN CONVERT(NVARCHAR(36), enum_value.enum_id)")
        );
    }

    #[test]
    fn null_option_attributes_are_omitted_but_present_attributes_are_preserved() {
        let mut dataset =
            serde_json::json!({
            "process": {
                "forms": [{
                    "form_fields": [{
                        "field_options": [
                            {"option": "without_attributes", "attributes": null},
                            {"option": "with_attributes", "attributes": [
                                {"id": "attribute-a", "active": true, "option_attribute": "a"},
                                {"id": "attribute-b", "active": false, "option_attribute": "b"}
                            ]}
                        ],
                        "child_forms": [{
                            "form_fields": [{
                                "field_options": [
                                    {"option": "nested_without_attributes", "attributes": null}
                                ]
                            }]
                        }]
                    }]
                }]
            }
        });

        omit_null_field_option_attributes(&mut dataset);

        let options = &dataset["process"]["forms"][0]["form_fields"][0]["field_options"];
        assert!(options[0].get("attributes").is_none());
        assert_eq!(options[1]["attributes"][0]["id"], "attribute-a");
        assert_eq!(options[1]["attributes"][0]["active"], true);
        assert_eq!(options[1]["attributes"][0]["option_attribute"], "a");
        assert_eq!(options[1]["attributes"][1]["active"], false);
        assert!(
            dataset["process"]["forms"][0]["form_fields"][0]["child_forms"][0]["form_fields"][0]["field_options"][0]
                .get("attributes")
                .is_none()
        );
    }

    #[test]
    fn invalid_dataset_json_is_reported() {
        let result = export_rows(
            ResultSet {
                rows: vec![DatabaseRow {
                    columns: vec![
                        DatabaseColumn {
                            name: "primary_hospital_id".to_owned(),
                            value: DatabaseValue::Text("H1".to_owned()),
                        },
                        DatabaseColumn {
                            name: "process_value_id".to_owned(),
                            value: DatabaseValue::Uuid(Uuid::from_u128(1)),
                        },
                        DatabaseColumn {
                            name: "dataset_json".to_owned(),
                            value: DatabaseValue::Text("not-json".to_owned()),
                        }
                    ],
                }],
            },
            std::path::Path::new("/tmp"),
            false
        );

        assert!(result.unwrap_err().contains("invalid JSON"));
    }
}
