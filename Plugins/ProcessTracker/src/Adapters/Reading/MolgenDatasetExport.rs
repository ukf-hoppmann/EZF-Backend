//! Molgen adapter for exporting datasets through neutral database contracts.

use crate::{
    Adapters::Reading::Molgen::MolgenProcessSource,
    Application::dataset_export::{ DatasetExportSource, ExportDatasetRequest },
};
use Common::Database::read_sql_asset;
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
use rust_embed::RustEmbed;
use serde_json::Value;
use std::fs;
use uuid::Uuid;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const DATABASE_PLUGIN: &str = "MolgenDB";
const DATASET_EXPORT_QUERY: &str = "datasets_export.sql";

fn execute_query(request: QueryRequest) -> Result<ResultSet, String> {
    let plugin_dir = UseCases::GetPluginDatabaseConfigPath(DATABASE_PLUGIN)
        .to_string_lossy()
        .to_string();
    UseCases::Plugin::Factory
        ::load_plugin_if_missing(DATABASE_PLUGIN, &plugin_dir)
        .map_err(|error| error.to_string())?;
    let response = UseCases::Plugin::Factory
        ::with_plugin_by_name(DATABASE_PLUGIN, |plugin| {
            plugin.execute_database(DatabaseRequest::Query(request))
        })
        .ok_or_else(|| "MolgenDB plugin is not loaded".to_owned())?
        .map_err(|error| error.to_string())?;
    match response {
        DatabaseResponse::Query(result_set) => Ok(result_set),
        DatabaseResponse::Execute(_) =>
            Err("MolgenDB returned an execution result for a dataset export query".to_owned()),
    }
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

fn nest_child_forms(dataset: &mut Value) {
    let Some(process) = dataset.get_mut("process").and_then(Value::as_object_mut) else {
        return;
    };
    let Some(flat_forms) = process
        .remove("forms")
        .and_then(|value| value.as_array().cloned()) else {
        return;
    };

    let mut roots = Vec::new();
    let mut children = Vec::new();
    for form in flat_forms {
        if form.get("__parent_form_value_id").and_then(Value::as_str).is_some() {
            children.push(form);
        } else {
            roots.push(form);
        }
    }

    fn attach(form: &mut Value, children: &[Value], strip_parent_value_for_direct_child: bool) {
        let form_id = form
            .get("form_value_id")
            .and_then(Value::as_str)
            .or_else(|| form.get("__root_form_value_id").and_then(Value::as_str))
            .map(str::to_owned);

        let Some(form_id) = form_id else {
            return;
        };
        let Some(fields) = form.get_mut("form_fields").and_then(Value::as_array_mut) else {
            return;
        };

        for field in fields {
            let Some(field_id) = field
                .get("field_id")
                .and_then(Value::as_str)
                .map(str::to_owned) else {
                continue;
            };

            let mut nested = Vec::new();
            for child in children {
                if
                    child.get("__parent_form_value_id").and_then(Value::as_str) ==
                        Some(form_id.as_str()) &&
                    child.get("__parent_field_id").and_then(Value::as_str) ==
                        Some(field_id.as_str())
                {
                    let mut child = child.clone();
                    attach(&mut child, children, false);
                    if strip_parent_value_for_direct_child {
                        if let Some(object) = child.as_object_mut() {
                            object.remove("parent_form_value_id");
                        }
                    }
                    if let Some(object) = child.as_object_mut() {
                        object.remove("__parent_field_id");
                        object.remove("__parent_form_value_id");
                        object.remove("__root_form_value_id");
                    }
                    nested.push(child);
                }
            }
            if !nested.is_empty() {
                field["child_forms"] = Value::Array(nested);
            }
        }
    }

    for form in &mut roots {
        attach(form, &children, true);
        if let Some(object) = form.as_object_mut() {
            object.remove("__root_form_value_id");
            object.remove("__parent_form_value_id");
            object.remove("__parent_field_id");
        }
    }

    process.insert("forms".to_owned(), Value::Array(roots));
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
            &request.path,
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
