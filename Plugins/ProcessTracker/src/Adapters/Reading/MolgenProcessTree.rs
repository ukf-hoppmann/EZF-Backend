//! SQL Server adapter for the recursive process tree endpoint.

use crate::{
    Adapters::Reading::{
        Molgen::MolgenProcessSource,
        MolgenFormTree::{ nest_child_forms_with, nest_template_child_forms },
    },
    Application::process_tree::{ GetProcessTreeRequest, ProcessTreeSource, ProcessTreeTarget },
    Support::read_sql_asset,
};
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
use serde_json::{ json, Value };

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const PROCESS_VALUE_TREE_QUERY: &str = "get_tree_by_process_value_id.sql";
const PROCESS_TREE_QUERY: &str = "get_tree_by_process_id.sql";

fn execute_query(request: QueryRequest) -> Result<ResultSet, String> {
    PluginContracts::ApiContract::execute_database_query(
        DatabaseRequest::Query(request),
        "get process tree"
    )
}

fn build_query(request: &GetProcessTreeRequest) -> Result<QueryRequest, String> {
    let (asset, parameters) = match request.target {
        ProcessTreeTarget::Template { process_id, include_inactive } =>
            (
                PROCESS_TREE_QUERY,
                vec![
                    DatabaseParameter::new(DatabaseValue::Uuid(process_id)),
                    DatabaseParameter::new(DatabaseValue::Bool(include_inactive))
                ],
            ),
        ProcessTreeTarget::ProcessValue { process_value_id } =>
            (
                PROCESS_VALUE_TREE_QUERY,
                vec![DatabaseParameter::new(DatabaseValue::Uuid(process_value_id))],
            ),
    };
    let statement = read_sql_asset::<SqlAssets>(asset).ok_or_else(|| {
        format!("ProcessTracker SQL asset '{asset}' is missing")
    })?;
    Ok(QueryRequest {
        statement,
        parameters,
        columns: vec![
            ResultColumn::new("process_value_id", DatabaseType::Uuid),
            ResultColumn::new("process_json", DatabaseType::Text)
        ],
    })
}

fn required_text(row: &DatabaseRow, name: &str) -> Result<String, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(value.clone()),
        Some(DatabaseValue::Null(_)) => Err(format!("process-tree column '{name}' is NULL")),
        Some(_) => Err(format!("process-tree column '{name}' has an unexpected type")),
        None => Err(format!("process-tree column '{name}' is missing")),
    }
}

fn remove_null_field_option_properties(value: &mut Value) {
    match value {
        Value::Object(object) => {
            if let Some(Value::Array(options)) = object.get_mut("field_options") {
                for option in options {
                    if let Some(option_object) = option.as_object_mut() {
                        for property in ["active", "value"] {
                            let val = option_object.get(property);
                            let mut shall_removed = matches!(val, Some(Value::Null));
                            shall_removed = shall_removed || matches!(val, Some(Value::Bool(true)));
                            shall_removed =
                                shall_removed || matches!(val, Some(Value::Bool(false)));
                            if shall_removed {
                                option_object.remove(property);
                            }
                        }
                    }
                }
            }

            for child in object.values_mut() {
                remove_null_field_option_properties(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                remove_null_field_option_properties(item);
            }
        }
        _ => {}
    }
}

fn tree_from_process_json(mut process: Value, template: bool) -> Result<Value, String> {
    if !process.is_object() {
        return Err("process-tree query returned a non-object process JSON value".to_owned());
    }

    remove_null_field_option_properties(&mut process);

    let mut wrapper = json!({"process": process});
    if template {
        nest_template_child_forms(&mut wrapper);
    } else {
        nest_child_forms_with(&mut wrapper, false);
    }
    process = wrapper
        .get_mut("process")
        .map(Value::take)
        .ok_or_else(|| "process-tree nesting removed the process object".to_owned())?;

    // Root forms are process-form definitions; the dataset export also omits their
    // form_value_id. Child form instances retain their UUID and parent reference.
    if let Some(forms) = process.get_mut("forms").and_then(Value::as_array_mut) {
        for form in forms {
            if let Some(object) = form.as_object_mut() {
                if object.get("form_value_id").map(Value::is_null).unwrap_or(false) {
                    object.remove("form_value_id");
                }
                object.remove("parent_form_value_id");
            }
        }
    }

    Ok(process)
}

fn read_rows(result_set: ResultSet, template: bool) -> Result<Vec<Value>, String> {
    result_set.rows
        .iter()
        .map(|row| {
            // Ensure a row always has its typed key, even though the UUID is also
            // represented inside process_json. This catches DB contract mismatches.
            match (template, row.get("process_value_id")) {
                (true, Some(DatabaseValue::Null(DatabaseType::Uuid))) => {}
                (false, Some(DatabaseValue::Uuid(_))) => {}
                (true, Some(DatabaseValue::Uuid(_))) => {
                    return Err("template tree unexpectedly contains a process-value ID".to_owned());
                }
                (false, Some(DatabaseValue::Null(_))) => {
                    return Err("process-value ID is NULL for an instance tree".to_owned());
                }
                (_, Some(_)) => {
                    return Err(
                        "process-tree column 'process_value_id' has an unexpected type".to_owned()
                    );
                }
                (_, None) => {
                    return Err("process-tree column 'process_value_id' is missing".to_owned());
                }
            }

            let json = required_text(row, "process_json")?;
            let process: Value = serde_json
                ::from_str(&json)
                .map_err(|error| format!("process-tree query returned invalid JSON: {error}"))?;
            tree_from_process_json(process, template)
        })
        .collect()
}

impl ProcessTreeSource for MolgenProcessSource {
    fn get_process_tree(&self, request: &GetProcessTreeRequest) -> Result<Vec<Value>, String> {
        read_rows(execute_query(build_query(request)?)?, request.is_template())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DatabaseContracts::DatabaseColumn;
    use uuid::Uuid;

    #[test]
    fn query_selects_separate_template_and_instance_sql_contracts() {
        let process_id = Uuid::from_u128(1);
        let template_query = build_query(
            &(GetProcessTreeRequest {
                target: ProcessTreeTarget::Template {
                    process_id,
                    include_inactive: true,
                },
            })
        ).expect("process template SQL must be embedded");

        assert_eq!(template_query.parameters.len(), 2);
        assert!(
            matches!(&template_query.parameters[0].value, DatabaseValue::Uuid(id) if *id == process_id)
        );
        assert!(matches!(&template_query.parameters[1].value, DatabaseValue::Bool(true)));
        assert_eq!(template_query.columns[0].name, "process_value_id");
        assert_eq!(template_query.columns[1].name, "process_json");
        assert!(template_query.statement.contains("@processId"));
        assert!(template_query.statement.contains("@includeInactive"));
        assert!(template_query.statement.contains("TemplateFormTree"));
        assert!(template_query.statement.contains("form_form_fields"));
        assert!(template_query.statement.contains("field_definition.active AS active"));

        let value_id = Uuid::from_u128(2);
        let instance_query = build_query(
            &(GetProcessTreeRequest {
                target: ProcessTreeTarget::ProcessValue { process_value_id: value_id },
            })
        ).expect("process-value SQL must be embedded");

        assert_eq!(instance_query.parameters.len(), 1);
        assert!(
            matches!(&instance_query.parameters[0].value, DatabaseValue::Uuid(id) if *id == value_id)
        );
        assert!(instance_query.statement.contains("@processValueId"));
        assert!(instance_query.statement.contains("pv.id = @processValueId"));
        assert!(!instance_query.statement.contains("text_values"));
        assert!(!instance_query.statement.contains("field_value"));
    }

    #[test]
    fn nesting_preserves_uuid_relationships_and_omits_field_values() {
        let process_json =
            json!({
            "process_id": "11111111-1111-1111-1111-111111111111",
            "process_name": "Organoids",
            "process_value_id": "22222222-2222-2222-2222-222222222222",
            "forms": [
                {
                    "form_id": "33333333-3333-3333-3333-333333333333",
                    "form_name": "Root",
                    "form_label": "Root",
                    "form_value_id": null,
                    "parent_form_value_id": null,
                    "__root_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__parent_form_value_id": null,
                    "__parent_field_id": null,
                    "form_fields": [
                        {
                            "field_id": "55555555-5555-5555-5555-555555555555",
                            "field_name": "Root|$|Child",
                            "field_label": "Child",
                            "active": false,
                            "child_form_id": "66666666-6666-6666-6666-666666666666",
                            "field_options": [
                                {
                                    "id": "dddddddd-dddd-dddd-dddd-dddddddddddd",
                                    "option": "child_formvalue_label",
                                    "value": {"active": ["88888888-8888-8888-8888-888888888888"]}
                                },
                                {
                                    "id": "eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee",
                                    "option": "required_field",
                                }
                            ]
                        }
                    ]
                },
                {
                    "form_id": "66666666-6666-6666-6666-666666666666",
                    "form_name": "Root|$|Child",
                    "form_label": "Child",
                    "form_value_id": "77777777-7777-7777-7777-777777777777",
                    "parent_form_value_id": null,
                    "__root_form_value_id": null,
                    "__parent_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__parent_field_id": "55555555-5555-5555-5555-555555555555",
                    "form_fields": [
                        {
                            "field_id": "88888888-8888-8888-8888-888888888888",
                            "field_name": "Child|$|Name",
                            "field_label": "Name",
                            "active": true
                        },
                        {
                            "field_id": "99999999-9999-9999-9999-999999999999",
                            "field_name": "Child|$|Passage",
                            "field_label": "Passage",
                            "child_form_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"
                        }
                    ]
                },
                {
                    "form_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
                    "form_name": "Child|$|Passage",
                    "form_label": "Passage",
                    "form_value_id": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
                    "parent_form_value_id": "77777777-7777-7777-7777-777777777777",
                    "__root_form_value_id": null,
                    "__parent_form_value_id": "77777777-7777-7777-7777-777777777777",
                    "__parent_field_id": "99999999-9999-9999-9999-999999999999",
                    "form_fields": []
                }
            ]
        });

        let tree = tree_from_process_json(process_json, false).expect("tree should be nested");
        assert_eq!(tree["process_id"], "11111111-1111-1111-1111-111111111111");
        assert!(tree["forms"][0].get("form_value_id").is_none());
        assert!(tree["forms"][0].get("parent_form_value_id").is_none());
        assert_eq!(
            tree["forms"][0]["form_fields"][0]["child_forms"][0]["form_value_id"],
            "77777777-7777-7777-7777-777777777777"
        );
        assert_eq!(tree["forms"][0]["form_fields"][0]["active"], false);
        let child = &tree["forms"][0]["form_fields"][0]["child_forms"][0];
        assert_eq!(child["form_fields"][0]["active"], true);
        assert!(
            child
                .get("parent_form_value_id")
                .expect("direct child parent key is explicit")
                .is_null()
        );
        assert_eq!(
            child["form_fields"][1]["child_forms"][0]["parent_form_value_id"],
            "77777777-7777-7777-7777-777777777777"
        );
        assert_eq!(
            child["form_fields"][1]["child_forms"][0]["form_value_id"],
            "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"
        );
        assert!(tree.to_string().find("field_value").is_none());
        let options = &tree["forms"][0]["form_fields"][0]["field_options"];
        assert_eq!(options[0]["value"]["active"][0], "88888888-8888-8888-8888-888888888888");
    }

    #[test]
    fn template_query_accepts_a_null_process_value_column_and_builds_one_tree() {
        let process_json =
            serde_json::json!({
            "process_id": "11111111-1111-1111-1111-111111111111",
            "process_name": "Template process",
            "forms": []
        }).to_string();
        let trees = read_rows(
            ResultSet {
                rows: vec![DatabaseRow {
                    columns: vec![
                        DatabaseColumn {
                            name: "process_value_id".to_owned(),
                            value: DatabaseValue::Null(DatabaseType::Uuid),
                        },
                        DatabaseColumn {
                            name: "process_json".to_owned(),
                            value: DatabaseValue::Text(process_json),
                        }
                    ],
                }],
            },
            true
        ).expect("template result must allow a NULL process-value ID");

        assert_eq!(trees.len(), 1);
        assert_eq!(trees[0]["process_id"], "11111111-1111-1111-1111-111111111111");
        assert_eq!(trees[0]["forms"], serde_json::json!([]));
    }

    #[test]
    fn invalid_process_json_is_reported() {
        let result = read_rows(
            ResultSet {
                rows: vec![DatabaseRow {
                    columns: vec![
                        DatabaseColumn {
                            name: "process_value_id".to_owned(),
                            value: DatabaseValue::Uuid(Uuid::from_u128(1)),
                        },
                        DatabaseColumn {
                            name: "process_json".to_owned(),
                            value: DatabaseValue::Text("not-json".to_owned()),
                        }
                    ],
                }],
            },
            false
        );

        assert!(result.unwrap_err().contains("invalid JSON"));
    }
}
