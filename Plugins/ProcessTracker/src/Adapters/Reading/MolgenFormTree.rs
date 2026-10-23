//! Shared recursive form-tree assembly for ProcessTracker read operations.

use serde_json::Value;

pub(crate) fn nest_child_forms(dataset: &mut Value) {
    nest_child_forms_with(dataset, true);
}

/// Build the recursive child-form tree. The API tree endpoint retains an explicit
/// `parent_form_value_id: null` for direct children, while dataset export keeps its legacy shape.
pub(crate) fn nest_child_forms_with(
    dataset: &mut Value,
    strip_parent_value_for_direct_child: bool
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
        attach(form, &children, strip_parent_value_for_direct_child);
        if let Some(object) = form.as_object_mut() {
            object.remove("__root_form_value_id");
            object.remove("__parent_form_value_id");
            object.remove("__parent_field_id");
        }
    }

    process.insert("forms".to_owned(), Value::Array(roots));
}
