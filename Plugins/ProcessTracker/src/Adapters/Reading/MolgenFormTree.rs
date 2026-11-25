//! Shared recursive form-tree assembly for ProcessTracker read operations.

use serde_json::Value;

pub(crate) fn nest_child_forms(dataset: &mut Value) {
    nest_child_forms_with(dataset, true);
}

pub(crate) fn nest_child_forms_with(
    dataset: &mut Value,
    strip_parent_value_for_direct_child: bool
) {
    nest_child_forms_with_options(dataset, strip_parent_value_for_direct_child, false);
}

/// Assembles a process-value tree and orders each sibling list by its form-value
/// creation timestamp, newest first.
pub(crate) fn nest_process_value_child_forms(dataset: &mut Value) {
    nest_child_forms_with_options(dataset, false, true);
}

fn nest_child_forms_with_options(
    dataset: &mut Value,
    strip_parent_value_for_direct_child: bool,
    sort_children_by_created_at: bool
) {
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

    if sort_children_by_created_at {
        // Sorting the complete child list is sufficient: attach() filters it for
        // one parent/field at a time while preserving this relative order.
        // SQL emits a fixed ISO-8601 representation for this internal key.
        children.sort_by(|left, right| {
            let left_created_at = left
                .get("__form_value_created_at")
                .and_then(Value::as_str);
            let right_created_at = right
                .get("__form_value_created_at")
                .and_then(Value::as_str);

            right_created_at
                .cmp(&left_created_at)
                .then_with(|| {
                    left.get("form_value_id")
                        .and_then(Value::as_str)
                        .cmp(&right.get("form_value_id").and_then(Value::as_str))
                })
        });
    }

    fn attach(
        form: &mut Value,
        children: &[Value],
        strip_parent_value_for_direct_child: bool,
        derive_parent_value_from_internal: bool
    ) {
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

                    if derive_parent_value_from_internal {
                        if
                            let Some(parent_form_value_id) = child
                                .get("__parent_form_value_id")
                                .cloned()
                        {
                            if let Some(object) = child.as_object_mut() {
                                object.insert(
                                    "parent_form_value_id".to_owned(),
                                    parent_form_value_id
                                );
                            }
                        }
                    }
                    attach(&mut child, children, false, derive_parent_value_from_internal);
                    if strip_parent_value_for_direct_child {
                        if let Some(object) = child.as_object_mut() {
                            object.remove("parent_form_value_id");
                        }
                    }
                    if let Some(object) = child.as_object_mut() {
                        object.remove("__form_value_created_at");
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
        attach(
            form,
            &children,
            strip_parent_value_for_direct_child,
            !strip_parent_value_for_direct_child
        );
        if let Some(object) = form.as_object_mut() {
            object.remove("__root_form_value_id");
            object.remove("__form_value_created_at");
            object.remove("__parent_form_value_id");
            object.remove("__parent_field_id");
        }
    }

    process.insert("forms".to_owned(), Value::Array(roots));
}

pub(crate) fn nest_template_child_forms(dataset: &mut Value) {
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
        if form.get("__parent_tree_node_id").and_then(Value::as_str).is_some() {
            children.push(form);
        } else {
            roots.push(form);
        }
    }

    fn attach(form: &mut Value, children: &[Value]) {
        let Some(node_id) = form
            .get("__tree_node_id")
            .and_then(Value::as_str)
            .map(str::to_owned) else {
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
                    child.get("__parent_tree_node_id").and_then(Value::as_str) ==
                        Some(node_id.as_str()) &&
                    child.get("__parent_field_id").and_then(Value::as_str) ==
                        Some(field_id.as_str())
                {
                    let mut child = child.clone();
                    attach(&mut child, children);
                    if let Some(object) = child.as_object_mut() {
                        object.remove("__tree_node_id");
                        object.remove("__parent_tree_node_id");
                        object.remove("__parent_field_id");
                        object.remove("form_value_id");
                        object.remove("parent_form_value_id");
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
        attach(form, &children);
        if let Some(object) = form.as_object_mut() {
            object.remove("__tree_node_id");
            object.remove("__parent_tree_node_id");
            object.remove("__parent_field_id");
            object.remove("form_value_id");
            object.remove("parent_form_value_id");
        }
    }

    process.insert("forms".to_owned(), Value::Array(roots));
}

#[cfg(test)]
mod template_tree_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn template_tree_nests_definition_children_without_instance_ids() {
        let mut dataset =
            json!({
            "process": {
                "process_id": "11111111-1111-1111-1111-111111111111",
                "forms": [
                    {
                        "form_id": "22222222-2222-2222-2222-222222222222",
                        "__tree_node_id": "root",
                        "__parent_tree_node_id": null,
                        "form_value_id": null,
                        "form_fields": [{
                            "field_id": "33333333-3333-3333-3333-333333333333"
                        }]
                    },
                    {
                        "form_id": "44444444-4444-4444-4444-444444444444",
                        "__tree_node_id": "root/333/444",
                        "__parent_tree_node_id": "root",
                        "__parent_field_id": "33333333-3333-3333-3333-333333333333",
                        "form_value_id": "55555555-5555-5555-5555-555555555555",
                        "form_fields": []
                    }
                ]
            }
        });

        nest_template_child_forms(&mut dataset);
        let root = &dataset["process"]["forms"][0];
        let child = &root["form_fields"][0]["child_forms"][0];
        assert_eq!(child["form_id"], "44444444-4444-4444-4444-444444444444");
        assert!(child.get("form_value_id").is_none());
        assert!(child.get("__tree_node_id").is_none());
        assert!(child.get("__parent_tree_node_id").is_none());
        assert!(root.get("__tree_node_id").is_none());
        assert_eq!(root["form_id"], "22222222-2222-2222-2222-222222222222");
    }
}
