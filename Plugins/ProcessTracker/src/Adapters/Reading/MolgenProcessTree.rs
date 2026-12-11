//! SQL Server adapter for the recursive process tree endpoint.

use crate::{
    Adapters::Reading::{
        Molgen::MolgenProcessSource,
        MolgenFormTree::{ nest_process_value_child_forms, nest_template_child_forms },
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

fn tree_from_process_json(mut process: Value, template: bool) -> Result<Value, String> {
    if !process.is_object() {
        return Err("process-tree query returned a non-object process JSON value".to_owned());
    }

    // SQL applies the endpoint-specific projection. The adapter assembles the public
    // tree and removes nullable attributes so all read endpoints share one contract.
    let mut wrapper = json!({"process": process});
    if template {
        nest_template_child_forms(&mut wrapper);
    } else {
        nest_process_value_child_forms(&mut wrapper);
    }
    process = wrapper
        .get_mut("process")
        .map(Value::take)
        .ok_or_else(|| "process-tree nesting removed the process object".to_owned())?;

    omit_null_field_option_attributes(&mut process);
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
    fn null_field_option_attributes_are_omitted_but_objects_are_preserved() {
        let mut process =
            json!({
            "forms": [{
                "form_fields": [{
                    "field_options": [
                        {"option": "without_attributes", "attributes": null},
                        {"option": "with_attributes", "attributes": [{
                            "id": "11111111-1111-1111-1111-111111111111",
                            "active": false,
                            "option_attribute": "highlighted"
                        }]}
                    ]
                }]
            }]
        });

        omit_null_field_option_attributes(&mut process);

        let options = &process["forms"][0]["form_fields"][0]["field_options"];
        assert!(options[0].get("attributes").is_none());
        assert_eq!(options[1]["attributes"][0]["active"], false);
        assert_eq!(options[1]["attributes"][0]["option_attribute"], "highlighted");
    }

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
        assert!(template_query.statement.contains("field_definition.field_type AS field_type"));
        assert!(template_query.statement.contains("CurrentEnumOptions AS"));
        assert!(template_query.statement.contains("enum_option.enum_option AS [option]"));
        assert!(template_query.statement.contains("enum_option.enum_position AS position"));
        assert!(template_query.statement.contains("enum_option.active AS active"));
        assert!(template_query.statement.contains("ORDER BY enum_option.enum_position"));
        assert_eq!(
            template_query.statement.matches("FOR JSON PATH, INCLUDE_NULL_VALUES").count(),
            1
        );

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
        assert!(
            instance_query.statement.contains(
                "CONVERT(NVARCHAR(36), process_definition.id) AS process_id"
            )
        );
        assert!(!instance_query.statement.contains("process_definition.active AS active"));
        assert!(instance_query.statement.contains("pv.active AS active"));
        assert!(!instance_query.statement.contains("process_value_active"));
        assert!(instance_query.statement.contains("form_definition.active AS active"));
        assert!(instance_query.statement.contains("field_definition.active AS active"));
        assert!(instance_query.statement.contains("field_option.active AS active"));
        assert!(
            instance_query.statement.contains("root_form_value.created_at AS form_value_created_at")
        );
        assert!(
            instance_query.statement.contains("child_value.created_at AS form_value_created_at")
        );
        assert!(instance_query.statement.contains("AS __form_value_created_at"));
        assert!(instance_query.statement.contains("ft.form_position"));
        assert!(instance_query.statement.contains("field_definition.field_type"));
        assert!(instance_query.statement.contains("WHEN ft.depth = 0 THEN ft.form_position"));
        assert!(instance_query.statement.contains("ft.current_form_value_id) AS form_value_id"));
        assert!(instance_query.statement.contains("ft.parent_form_value_id)"));
        // Child-form instances must still be expanded only through persisted
        // form_form_values relationships. The FORM-field projection itself is
        // unconditional so uninstantiated children remain visible via child_form_id.
        assert!(instance_query.statement.contains("FROM FormTree AS parent_tree"));
        assert!(
            instance_query.statement.contains(
                "ON ffv.form_value_id = parent_tree.current_form_value_id"
            )
        );
        assert!(
            instance_query.statement.contains("child_value.id = ffv.child_form_value_id")
        );
        assert!(instance_query.statement.contains("AS child_form_id"));
        assert!(
            !instance_query.statement.contains(
                "FROM FormTreeWithPosition AS child_ft"
            ),
            "FORM fields must not be gated on the presence of instantiated child forms"
        );
        assert!(
            instance_query.statement.contains("AND UPPER(field_definition.field_type) = 'FORM'")
        );
        assert!(!instance_query.statement.contains("CurrentEnumOptions"));
        assert!(!instance_query.statement.contains("INCLUDE_NULL_VALUES"));
        assert!(!instance_query.statement.contains("text_values"));
        assert!(!instance_query.statement.contains("field_value"));
    }

    #[test]
    fn nesting_preserves_uuid_relationships_and_omits_field_values() {
        let process_json =
            json!({
            "process_name": "Organoids",
            "process_value_id": "22222222-2222-2222-2222-222222222222",
            "current_step": 1,
            "forms": [
                {
                    "form_id": "33333333-3333-3333-3333-333333333333",
                    "form_label": "Root",
                    "form_position": 0,
                    "form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__root_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "form_fields": [{
                        "field_id": "55555555-5555-5555-5555-555555555555",
                        "field_label": "Child",
                        "field_type": "form",
                        "child_form_id": "66666666-6666-6666-6666-666666666666",
                        "field_options": [
                            {
                                "id": "dddddddd-dddd-dddd-dddd-dddddddddddd",
                                "option": "child_formvalue_label",
                                "value": {"active": ["88888888-8888-8888-8888-888888888888"]}
                            },
                            {
                                "id": "eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee",
                                "option": "required_field"
                            }
                        ]
                    }]
                },
                {
                    "form_id": "66666666-6666-6666-6666-666666666666",
                    "form_label": "Child",
                    "form_value_id": "77777777-7777-7777-7777-777777777777",
                    "parent_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__parent_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__parent_field_id": "55555555-5555-5555-5555-555555555555",
                    "form_fields": [{
                        "field_id": "99999999-9999-9999-9999-999999999999",
                        "field_label": "Passage",
                        "field_type": "FORM",
                        "child_form_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"
                    }]
                },
                {
                    "form_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
                    "form_label": "Passage",
                    "form_value_id": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
                    "parent_form_value_id": "77777777-7777-7777-7777-777777777777",
                    "__parent_form_value_id": "77777777-7777-7777-7777-777777777777",
                    "__parent_field_id": "99999999-9999-9999-9999-999999999999"
                },
                {
                    "form_id": "cccccccc-cccc-cccc-cccc-cccccccccccc",
                    "form_label": "Another Form",
                    "form_position": 1,
                    "form_value_id": "dddddddd-dddd-dddd-dddd-dddddddddddd",
                    "__root_form_value_id": "dddddddd-dddd-dddd-dddd-dddddddddddd"
                }
            ]
        });

        let tree = tree_from_process_json(process_json, false).expect("tree should be nested");
        assert_eq!(tree["current_step"], 1);
        assert_eq!(tree["forms"][0]["form_position"], 0);
        assert_eq!(tree["forms"][0]["form_value_id"], "44444444-4444-4444-4444-444444444444");
        assert!(tree["forms"][0].get("parent_form_value_id").is_none());
        assert_eq!(
            tree["forms"][0]["form_fields"][0]["child_forms"][0]["form_value_id"],
            "77777777-7777-7777-7777-777777777777"
        );
        assert_eq!(tree["forms"][0]["form_fields"].as_array().map(Vec::len), Some(1));
        assert_eq!(tree["forms"][0]["form_fields"][0]["field_type"], "form");

        let child = &tree["forms"][0]["form_fields"][0]["child_forms"][0];
        assert_eq!(child["form_fields"].as_array().map(Vec::len), Some(1));
        assert_eq!(child["form_fields"][0]["field_type"], "FORM");
        assert_eq!(child["form_fields"][0]["field_label"], "Passage");
        assert!(child.get("form_position").is_none());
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
    fn process_value_tree_sorts_child_forms_newest_first_at_every_level() {
        let process_json =
            json!({
            "process_id": "11111111-1111-1111-1111-111111111111",
            "process_name": "Organoids",
            "process_value_id": "22222222-2222-2222-2222-222222222222",
            "current_step": 2,
            "active": true,
            "forms": [
                {
                    "form_id": "33333333-3333-3333-3333-333333333333",
                    "form_label": "Root",
                    "form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__root_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__form_value_created_at": "2026-01-01T08:00:00.0000000",
                    "active": true,
                    "form_fields": [{
                        "field_id": "55555555-5555-5555-5555-555555555555",
                        "field_label": "Child forms",
                        "field_type": "FORM",
                        "active": true
                    }]
                },
                {
                    "form_id": "66666666-6666-6666-6666-666666666666",
                    "form_label": "Older child",
                    "form_value_id": "77777777-7777-7777-7777-777777777777",
                    "__parent_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__parent_field_id": "55555555-5555-5555-5555-555555555555",
                    "__form_value_created_at": "2026-01-02T08:00:00.0000000"
                },
                {
                    "form_id": "88888888-8888-8888-8888-888888888888",
                    "form_label": "Newer child",
                    "form_value_id": "99999999-9999-9999-9999-999999999999",
                    "__parent_form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__parent_field_id": "55555555-5555-5555-5555-555555555555",
                    "__form_value_created_at": "2026-02-02T08:00:00.0000000",
                    "active": true,
                    "form_fields": [{
                        "field_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
                        "field_label": "Grandchild forms",
                        "field_type": "FORM",
                        "active": true
                    }]
                },
                {
                    "form_id": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
                    "form_label": "Older grandchild",
                    "form_value_id": "cccccccc-cccc-cccc-cccc-cccccccccccc",
                    "__parent_form_value_id": "99999999-9999-9999-9999-999999999999",
                    "__parent_field_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
                    "__form_value_created_at": "2026-02-03T08:00:00.0000000"
                },
                {
                    "form_id": "dddddddd-dddd-dddd-dddd-dddddddddddd",
                    "form_label": "Newest grandchild",
                    "form_value_id": "eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee",
                    "__parent_form_value_id": "99999999-9999-9999-9999-999999999999",
                    "__parent_field_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
                    "__form_value_created_at": "2026-03-03T08:00:00.0000000"
                }
            ]
        });

        let tree = tree_from_process_json(process_json, false).expect(
            "process-value tree should be nested"
        );

        assert_eq!(tree["process_id"], "11111111-1111-1111-1111-111111111111");
        assert_eq!(tree["active"], true);
        assert!(tree.get("process_value_active").is_none());
        assert_eq!(tree["forms"][0]["active"], true);
        assert_eq!(tree["forms"][0]["form_fields"][0]["active"], true);
        let children = &tree["forms"][0]["form_fields"][0]["child_forms"];
        assert_eq!(children[0]["active"], true);
        assert_eq!(children[0]["form_label"], "Newer child");
        assert_eq!(children[1]["form_label"], "Older child");

        let grandchildren = &children[0]["form_fields"][0]["child_forms"];
        assert_eq!(grandchildren[0]["form_label"], "Newest grandchild");
        assert_eq!(grandchildren[1]["form_label"], "Older grandchild");

        let serialized_tree = tree.to_string();
        assert!(!serialized_tree.contains("__form_value_created_at"));
    }

    #[test]
    fn process_value_tree_uses_flat_forms_when_no_child_form_instances_exist() {
        let process_json =
            json!({
            "process_name": "Organoids",
            "process_value_id": "22222222-2222-2222-2222-222222222222",
            "current_step": 1,
            "forms": [
                {
                    "form_id": "33333333-3333-3333-3333-333333333333",
                    "form_label": "Freeze Organoids",
                    "form_position": 0,
                    "form_value_id": "44444444-4444-4444-4444-444444444444",
                    "__root_form_value_id": "44444444-4444-4444-4444-444444444444"
                },
                {
                    "form_id": "66666666-6666-6666-6666-666666666666",
                    "form_label": "Another Form",
                    "form_position": 1,
                    "form_value_id": "77777777-7777-7777-7777-777777777777",
                    "__root_form_value_id": "77777777-7777-7777-7777-777777777777"
                }
            ]
        });

        let tree = tree_from_process_json(process_json, false).expect(
            "flat process-value tree should be built"
        );

        assert_eq!(tree["process_name"], "Organoids");
        assert_eq!(tree["process_value_id"], "22222222-2222-2222-2222-222222222222");
        assert_eq!(tree["current_step"], 1);
        assert_eq!(tree["forms"].as_array().map(Vec::len), Some(2));

        let first = &tree["forms"][0];
        assert_eq!(first["form_id"], "33333333-3333-3333-3333-333333333333");
        assert_eq!(first["form_label"], "Freeze Organoids");
        assert_eq!(first["form_position"], 0);
        assert_eq!(first["form_value_id"], "44444444-4444-4444-4444-444444444444");
        assert!(first.get("form_fields").is_none());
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
                        "field_type": "FORM",
                        "field_order": 2,
                        "active": true,
                        "field_options": [
                            {"id": "44444444-4444-4444-4444-444444444444", "option": "required_field", "active": true, "attributes": [
                                {"id": "cccccccc-cccc-cccc-cccc-cccccccccccc", "active": true, "option_attribute": "mandatory"},
                                {"id": "dddddddd-dddd-dddd-dddd-dddddddddddd", "active": false, "option_attribute": "highlighted"}
                            ]},
                            {"id": "55555555-5555-5555-5555-555555555555", "option": "child_formvalue_label", "value": {"active": ["66666666-6666-6666-6666-666666666666"]}, "active": true}
                        ],
                        "child_form_id": "77777777-7777-7777-7777-777777777777"
                    }, {
                        "field_id": "88888888-8888-8888-8888-888888888888",
                        "field_name": "Organoids|$|Freeze Organoids|$|Collection date",
                        "field_label": "Collection date",
                        "field_type": "date",
                        "field_order": 3,
                        "active": true
                    }, {
                        "field_id": "99999999-9999-9999-9999-999999999999",
                        "field_name": "Organoids|$|Freeze Organoids|$|Species",
                        "field_label": "Species",
                        "field_type": "enum",
                        "field_order": 4,
                        "active": true,
                        "enum_options": [
                            {"id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa", "option": "Human", "position": 0, "active": true},
                            {"id": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb", "option": "Mouse", "position": 1, "active": true}
                        ]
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
        assert_eq!(field["field_type"], "FORM");
        assert_eq!(field["field_order"], 2);
        assert_eq!(field["active"], true);
        assert_eq!(field["field_options"][0]["active"], true);
        assert_eq!(
            field["field_options"][0]["attributes"],
            json!([
                {
                    "id": "cccccccc-cccc-cccc-cccc-cccccccccccc",
                    "active": true,
                    "option_attribute": "mandatory"
                },
                {
                    "id": "dddddddd-dddd-dddd-dddd-dddddddddddd",
                    "active": false,
                    "option_attribute": "highlighted"
                }
            ])
        );
        assert!(field["field_options"][1].get("attributes").is_none());
        assert_eq!(field["field_options"][1]["active"], true);
        assert_eq!(
            field["field_options"][1]["value"]["active"][0],
            "66666666-6666-6666-6666-666666666666"
        );
        assert_eq!(tree["forms"][0]["form_fields"][1]["field_type"], "date");
        let enum_field = &tree["forms"][0]["form_fields"][2];
        assert_eq!(enum_field["field_type"], "enum");
        assert_eq!(enum_field["enum_options"].as_array().map(Vec::len), Some(2));
        assert_eq!(enum_field["enum_options"][0]["option"], "Human");
        assert_eq!(enum_field["enum_options"][1]["position"], 1);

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
    fn template_sql_includes_form_field_types() {
        let query = build_query(
            &(GetProcessTreeRequest {
                target: ProcessTreeTarget::Template {
                    process_id: Uuid::from_u128(3),
                    include_inactive: false,
                },
            })
        ).expect("template SQL must be embedded");

        assert!(query.statement.contains("field_definition.field_type AS field_type"));
        assert!(
            !query.statement.contains("WHEN UPPER(field_definition.field_type) = 'FORM' THEN NULL")
        );
        assert_eq!(query.statement.matches("FOR JSON PATH, INCLUDE_NULL_VALUES").count(), 1);
    }

    #[test]
    fn template_sql_includes_enum_options_and_honors_include_inactives() {
        let query = build_query(
            &(GetProcessTreeRequest {
                target: ProcessTreeTarget::Template {
                    process_id: Uuid::from_u128(6),
                    include_inactive: false,
                },
            })
        ).expect("template SQL must be embedded");

        assert!(query.statement.contains("CurrentEnumOptions AS"));
        assert!(query.statement.contains("PARTITION BY eo.id"));
        assert!(query.statement.contains("eo.changed_at DESC"));
        assert!(query.statement.contains("enum_option.enum_option AS [option]"));
        assert!(query.statement.contains("enum_option.enum_position AS position"));
        assert!(query.statement.contains("enum_option.active AS active"));
        assert!(query.statement.contains("enum_option_exists.rn_id = 1"));
        assert!(query.statement.contains("enum_option_exists.active = 1"));
        assert!(query.statement.contains("@includeInactive = 1 AND enum_option.rn_id = 1"));
        assert!(query.statement.contains("@includeInactive = 0 AND enum_option.active = 1"));
        assert!(query.statement.contains("ORDER BY enum_option.enum_position"));
    }

    #[test]
    fn sql_option_projection_preserves_active_flags_and_omits_other_null_properties() {
        let template_query = build_query(
            &(GetProcessTreeRequest {
                target: ProcessTreeTarget::Template {
                    process_id: Uuid::from_u128(4),
                    include_inactive: false,
                },
            })
        ).expect("template SQL must be embedded");
        let value_query = build_query(
            &(GetProcessTreeRequest {
                target: ProcessTreeTarget::ProcessValue {
                    process_value_id: Uuid::from_u128(5),
                },
            })
        ).expect("process-value SQL must be embedded");

        assert!(template_query.statement.contains("field_option.active AS active"));
        assert!(
            template_query.statement.contains("FROM field_option_attributes AS option_attribute")
        );
        assert!(
            template_query.statement.contains("option_attribute.field_option_id = field_option.id")
        );
        assert!(template_query.statement.contains("option_attribute.id AS id"));
        assert!(template_query.statement.contains("option_attribute.active AS active"));
        assert!(
            template_query.statement.contains("option_attribute.option_attribute AS attribute")
        );
        assert!(
            !template_query.statement.contains(
                "ELSE field_option.active\n                                            END AS active"
            )
        );
        assert_eq!(
            template_query.statement.matches("FOR JSON PATH, INCLUDE_NULL_VALUES").count(),
            1
        );

        // The process-value tree exposes the process-instance activation state
        // as the single root-level `active` flag, plus definition flags for
        // forms, form fields and option definitions.
        assert!(value_query.statement.contains("field_option.active AS active"));
        assert!(value_query.statement.contains("FROM field_option_attributes AS option_attribute"));
        assert!(
            value_query.statement.contains("option_attribute.field_option_id = field_option.id")
        );
        assert!(value_query.statement.contains("option_attribute.id AS id"));
        assert!(value_query.statement.contains("option_attribute.active AS active"));
        assert!(value_query.statement.contains("option_attribute.option_attribute AS attribute"));
        assert!(value_query.statement.contains("field_definition.active AS active"));
        assert!(value_query.statement.contains("form_definition.active AS active"));
        assert!(!value_query.statement.contains("process_definition.active AS active"));
        assert!(value_query.statement.contains("pv.active AS active"));
        assert!(!value_query.statement.contains("process_value_active"));
        assert!(!value_query.statement.contains("INCLUDE_NULL_VALUES"));
        assert!(value_query.statement.contains("field_link.active = 1"));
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
