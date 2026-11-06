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
                        // Preserve explicit activation flags (the API contract exposes
                        // active=true/false for ordinary field options). SQL NULL means
                        // that the property is not applicable and is omitted.
                        for property in ["active", "value"] {
                            if matches!(option_object.get(property), Some(Value::Null)) {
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

fn remove_template_form_field_types(value: &mut Value) {
    match value {
        Value::Object(object) => {
            let is_form_field = object
                .get("field_type")
                .and_then(Value::as_str)
                .map(|field_type| field_type.eq_ignore_ascii_case("form"))
                .unwrap_or(false);
            if is_form_field {
                // The child-form relationship is represented by child_form_id and
                // child_forms; a separate field_type="form" is redundant in the template.
                object.remove("field_type");
            }

            for child in object.values_mut() {
                remove_template_form_field_types(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                remove_template_form_field_types(item);
            }
        }
        _ => {}
    }
}

fn is_form_field(field: &Value) -> bool {
    field
        .get("field_type")
        .and_then(Value::as_str)
        .map(|field_type| field_type.eq_ignore_ascii_case("form"))
        .unwrap_or(false)
}

fn shape_process_value_form(form: &mut Value, is_root: bool) {
    let Some(object) = form.as_object_mut() else {
        return;
    };

    object.remove("form_name");
    if !is_root {
        object.remove("form_position");
    }

    let has_child_form_fields = object
        .get("form_fields")
        .and_then(Value::as_array)
        .map(|fields| {
            fields.iter().any(|field| {
                is_form_field(field) &&
                    field
                        .get("child_forms")
                        .and_then(Value::as_array)
                        .is_some_and(|children| !children.is_empty())
            })
        })
        .unwrap_or(false);

    if !has_child_form_fields {
        object.remove("form_fields");
        return;
    }

    if let Some(fields) = object.get_mut("form_fields").and_then(Value::as_array_mut) {
        // The response exposes only relationships between forms. Ordinary fields
        // (text, date, number, etc.) are intentionally omitted, including inside
        // nested child forms. Keep the comparison case-insensitive to tolerate
        // legacy values such as "FORM" or "FoRm".
        fields.retain(is_form_field);

        for field in fields {
            let Some(field_object) = field.as_object_mut() else {
                continue;
            };

            field_object.remove("field_name");

            if let Some(Value::Array(mut children)) = field_object.remove("child_forms") {
                if !children.is_empty() {
                    for child in &mut children {
                        shape_process_value_form(child, false);
                    }
                    field_object.insert("child_forms".to_owned(), Value::Array(children));
                }
            }
        }
    }
}

fn shape_process_value_tree(process: &mut Value) {
    let Some(object) = process.as_object_mut() else {
        return;
    };

    // The endpoint is addressed by process_value_id; the corresponding process
    // definition ID and internal form names are not part of this response contract.
    object.remove("process_id");

    if let Some(forms) = object.get_mut("forms").and_then(Value::as_array_mut) {
        for form in forms {
            shape_process_value_form(form, true);
        }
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

    if template {
        remove_template_form_field_types(&mut process);
    } else {
        if let Some(forms) = process.get_mut("forms").and_then(Value::as_array_mut) {
            for form in forms {
                if let Some(object) = form.as_object_mut() {
                    object.remove("parent_form_value_id");
                }
            }
        }
        shape_process_value_tree(&mut process);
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
        assert!(template_query.statement.contains("CAST(1 AS INT) AS current_step"));
        assert!(template_query.statement.contains("process_definition.active AS active"));
        assert!(template_query.statement.contains("ft.form_position"));
        assert!(template_query.statement.contains("field_definition.field_type"));
        assert!(template_query.statement.contains("form_field.field_position AS field_order"));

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
        assert!(instance_query.statement.contains("pv.current_step"));
        assert!(instance_query.statement.contains("ft.form_position"));
        assert!(instance_query.statement.contains("field_definition.field_type"));
        assert!(instance_query.statement.contains("ft.current_form_value_id) AS form_value_id"));
        assert!(instance_query.statement.contains("ft.parent_form_value_id)"));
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
            "current_step": 1,
            "forms": [
                {
                    "form_id": "33333333-3333-3333-3333-333333333333",
                    "form_name": "Root",
                    "form_label": "Root",
                    "form_position": 0,
                    "form_value_id": "44444444-4444-4444-4444-444444444444",
                    "parent_form_value_id": null,
                    "__root_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__parent_form_value_id": null,
                    "__parent_field_id": null,
                    "form_fields": [
                        {
                            "field_id": "55555555-5555-5555-5555-555555555555",
                            "field_name": "Root|$|Child",
                            "field_label": "Child",
                            "field_type": "form",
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
                        },
                        {
                            "field_id": "12121212-1212-1212-1212-121212121212",
                            "field_name": "Root|$|Date",
                            "field_label": "Date",
                            "field_type": "date"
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
                            "field_type": "str",
                            "active": true
                        },
                        {
                            "field_id": "99999999-9999-9999-9999-999999999999",
                            "field_name": "Child|$|Passage",
                            "field_label": "Passage",
                            "field_type": "FORM",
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
                },
                {
                    "form_id": "cccccccc-cccc-cccc-cccc-cccccccccccc",
                    "form_name": "Another root",
                    "form_label": "Another Form",
                    "form_position": 1,
                    "form_value_id": "dddddddd-dddd-dddd-dddd-dddddddddddd",
                    "parent_form_value_id": null,
                    "__root_form_value_id": "dddddddd-dddd-dddd-dddd-dddddddddddd",
                    "__parent_form_value_id": null,
                    "__parent_field_id": null,
                    "form_fields": [{
                        "field_id": "eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee",
                        "field_name": "Another root|$|Value",
                        "field_label": "Value",
                        "field_type": "str"
                    }]
                }
            ]
        });

        let tree = tree_from_process_json(process_json, false).expect("tree should be nested");
        assert!(tree.get("process_id").is_none());
        assert_eq!(tree["current_step"], 1);
        assert_eq!(tree["forms"][0]["form_position"], 0);
        assert!(tree["forms"][0].get("form_name").is_none());
        assert_eq!(tree["forms"][0]["form_value_id"], "44444444-4444-4444-4444-444444444444");
        assert!(tree["forms"][0].get("parent_form_value_id").is_none());
        assert_eq!(
            tree["forms"][0]["form_fields"][0]["child_forms"][0]["form_value_id"],
            "77777777-7777-7777-7777-777777777777"
        );
        assert_eq!(tree["forms"][0]["form_fields"][0]["active"], false);
        assert_eq!(tree["forms"][0]["form_fields"].as_array().map(Vec::len), Some(1));
        assert_eq!(tree["forms"][0]["form_fields"][0]["field_type"], "form");
        assert!(tree["forms"][0]["form_fields"][0].get("field_name").is_none());
        let child = &tree["forms"][0]["form_fields"][0]["child_forms"][0];
        assert_eq!(child["form_fields"].as_array().map(Vec::len), Some(1));
        assert_eq!(child["form_fields"][0]["field_type"], "FORM");
        assert_eq!(child["form_fields"][0]["field_label"], "Passage");
        assert!(child["form_fields"][0].get("active").is_none());
        assert!(child.get("form_position").is_none());
        assert!(child.get("form_name").is_none());
        assert_eq!(child["parent_form_value_id"], "44444444-4444-4444-4444-444444444444");
        assert_eq!(
            child["form_fields"][0]["child_forms"][0]["parent_form_value_id"],
            "77777777-7777-7777-7777-777777777777"
        );
        assert_eq!(
            child["form_fields"][0]["child_forms"][0]["form_value_id"],
            "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"
        );
        assert!(child["form_fields"][0]["child_forms"][0].get("form_fields").is_none());
        assert_eq!(tree["forms"][1]["form_label"], "Another Form");
        assert_eq!(tree["forms"][1]["form_position"], 1);
        assert_eq!(tree["forms"][1]["form_value_id"], "dddddddd-dddd-dddd-dddd-dddddddddddd");
        assert!(tree["forms"][1].get("form_fields").is_none());
        assert!(tree.to_string().find("field_value").is_none());
        let options = &tree["forms"][0]["form_fields"][0]["field_options"];
        assert_eq!(options[0]["value"]["active"][0], "88888888-8888-8888-8888-888888888888");
    }

    #[test]
    fn process_value_tree_uses_flat_forms_when_no_child_form_instances_exist() {
        let process_json =
            json!({
            "process_id": "11111111-1111-1111-1111-111111111111",
            "process_name": "Organoids",
            "process_value_id": "22222222-2222-2222-2222-222222222222",
            "current_step": 1,
            "forms": [
                {
                    "form_id": "33333333-3333-3333-3333-333333333333",
                    "form_name": "Freeze Organoids",
                    "form_label": "Freeze Organoids",
                    "form_position": 0,
                    "form_value_id": "44444444-4444-4444-4444-444444444444",
                    "parent_form_value_id": null,
                    "__root_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__parent_form_value_id": null,
                    "__parent_field_id": null,
                    "form_fields": [{
                        "field_id": "55555555-5555-5555-5555-555555555555",
                        "field_name": "Freeze Organoids|$|Date",
                        "field_label": "Date",
                        "field_type": "date"
                    }]
                },
                {
                    "form_id": "66666666-6666-6666-6666-666666666666",
                    "form_name": "Another Form",
                    "form_label": "Another Form",
                    "form_position": 1,
                    "form_value_id": "77777777-7777-7777-7777-777777777777",
                    "parent_form_value_id": null,
                    "__root_form_value_id": "77777777-7777-7777-7777-777777777777",
                    "__parent_form_value_id": null,
                    "__parent_field_id": null,
                    "form_fields": []
                }
            ]
        });

        let tree = tree_from_process_json(process_json, false).expect(
            "flat process-value tree should be built"
        );

        assert_eq!(tree["process_name"], "Organoids");
        assert_eq!(tree["process_value_id"], "22222222-2222-2222-2222-222222222222");
        assert_eq!(tree["current_step"], 1);
        assert!(tree.get("process_id").is_none());
        assert_eq!(tree["forms"].as_array().map(Vec::len), Some(2));

        let first = &tree["forms"][0];
        assert_eq!(first["form_id"], "33333333-3333-3333-3333-333333333333");
        assert_eq!(first["form_label"], "Freeze Organoids");
        assert_eq!(first["form_position"], 0);
        assert_eq!(first["form_value_id"], "44444444-4444-4444-4444-444444444444");
        assert!(first.get("form_fields").is_none());
        assert!(first.get("form_name").is_none());
        assert!(first.get("parent_form_value_id").is_none());

        let second = &tree["forms"][1];
        assert_eq!(second["form_label"], "Another Form");
        assert_eq!(second["form_position"], 1);
        assert_eq!(second["form_value_id"], "77777777-7777-7777-7777-777777777777");
        assert!(second.get("form_fields").is_none());
    }

    #[test]
    fn template_tree_exposes_dataset_shape_without_patient_value_ids() {
        let process_json =
            json!({
            "process_id": "11111111-1111-1111-1111-111111111111",
            "process_name": "Organoids",
            "current_step": 1,
            "active": true,
            "forms": [
                {
                    "form_id": "22222222-2222-2222-2222-222222222222",
                    "form_name": "Organoids|$|Freeze Organoids",
                    "form_label": "Freeze Organoids",
                    "form_position": 0,
                    "active": true,
                    "__tree_node_id": "root",
                    "__parent_tree_node_id": null,
                    "form_fields": [{
                        "field_id": "33333333-3333-3333-3333-333333333333",
                        "field_name": "Organoids|$|Freeze Organoids|$|Aliquots",
                        "field_label": "Aliquots",
                        "field_type": "FoRm",
                        "field_order": 2,
                        "active": true,
                        "field_options": [
                            {"id": "44444444-4444-4444-4444-444444444444", "option": "required_field", "active": true},
                            {"id": "55555555-5555-5555-5555-555555555555", "option": "child_formvalue_label", "active": null, "value": {"active": ["66666666-6666-6666-6666-666666666666"]}}
                        ],
                        "child_form_id": "77777777-7777-7777-7777-777777777777"
                    }]
                },
                {
                    "form_id": "77777777-7777-7777-7777-777777777777",
                    "form_name": "Aliquots_child_form",
                    "form_label": "Aliquots_child_form",
                    "form_position": 0,
                    "active": true,
                    "__tree_node_id": "root/333/777",
                    "__parent_tree_node_id": "root",
                    "__parent_field_id": "33333333-3333-3333-3333-333333333333",
                    "form_fields": []
                }
            ]
        });

        let tree = tree_from_process_json(process_json, true).expect(
            "template tree should be built"
        );
        assert_eq!(tree["current_step"], 1);
        assert_eq!(tree["active"], true);
        assert_eq!(tree["forms"][0]["form_position"], 0);
        assert_eq!(tree["forms"][0]["active"], true);
        let field = &tree["forms"][0]["form_fields"][0];
        assert!(field.get("field_type").is_none());
        assert_eq!(field["field_order"], 2);
        assert_eq!(field["active"], true);
        assert_eq!(field["field_options"][0]["active"], true);
        assert!(field["field_options"][1].get("active").is_none());
        assert_eq!(
            field["field_options"][1]["value"]["active"][0],
            "66666666-6666-6666-6666-666666666666"
        );

        let child = &field["child_forms"][0];
        assert_eq!(child["form_id"], "77777777-7777-7777-7777-777777777777");
        assert!(child.get("form_value_id").is_none());
        assert!(child.get("parent_form_value_id").is_none());
        assert!(tree.get("process_value_id").is_none());
        let serialized_tree = tree.to_string();
        assert!(serialized_tree.find("__tree_node_id").is_none());
        assert!(serialized_tree.find("\"form_value_id\"").is_none());
        assert!(serialized_tree.find("\"parent_form_value_id\"").is_none());
    }

    #[test]
    fn template_omits_form_field_type_but_preserves_scalar_types_recursively() {
        let mut tree =
            json!({
            "forms": [{
                "form_fields": [
                    {"field_type": "form", "child_forms": [{
                        "form_fields": [
                            {"field_type": "FORM"},
                            {"field_type": "str"}
                        ]
                    }]},
                    {"field_type": "date"}
                ]
            }]
        });

        remove_template_form_field_types(&mut tree);

        let fields = &tree["forms"][0]["form_fields"];
        assert!(fields[0].get("field_type").is_none());
        let child_fields = &fields[0]["child_forms"][0]["form_fields"];
        assert!(child_fields[0].get("field_type").is_none());
        assert_eq!(child_fields[1]["field_type"], "str");
        assert_eq!(fields[1]["field_type"], "date");
    }

    #[test]
    fn template_option_cleanup_preserves_boolean_active_flags() {
        let mut value =
            json!({
            "field_options": [
                {"option": "required_field", "active": true},
                {"option": "child_formvalue_label", "active": null, "value": {"active": ["field-id"]}}
            ]
        });

        remove_null_field_option_properties(&mut value);
        assert_eq!(value["field_options"][0]["active"], true);
        assert!(value["field_options"][1].get("active").is_none());
        assert_eq!(value["field_options"][1]["value"]["active"][0], "field-id");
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
