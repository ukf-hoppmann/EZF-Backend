//! Application boundary for loading a recursive process template or process-value instance tree.

use serde_json::Value;
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProcessTreeTarget {
    Template {
        process_id: Uuid,
        include_inactive: bool,
    },
    ProcessValue {
        process_value_id: Uuid,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GetProcessTreeRequest {
    pub target: ProcessTreeTarget,
}

impl GetProcessTreeRequest {
    pub(crate) fn is_template(&self) -> bool {
        matches!(self.target, ProcessTreeTarget::Template { .. })
    }
}

pub(crate) trait ProcessTreeSource: Send + Sync {
    fn get_process_tree(&self, request: &GetProcessTreeRequest) -> Result<Vec<Value>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GetProcessTreeError {
    Source(String),
}

impl fmt::Display for GetProcessTreeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for GetProcessTreeError {}

fn remove_process_value_ids(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.remove("process_value_id");
            object.remove("process_value_ids");
            for child in object.values_mut() {
                remove_process_value_ids(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                remove_process_value_ids(item);
            }
        }
        _ => {}
    }
}

pub(crate) fn get_process_tree_with(
    source: &dyn ProcessTreeSource,
    request: &GetProcessTreeRequest
) -> Result<Vec<Value>, GetProcessTreeError> {
    let mut trees = source.get_process_tree(request).map_err(GetProcessTreeError::Source)?;

    if request.is_template() {
        for tree in &mut trees {
            remove_process_value_ids(tree);
        }
    }

    Ok(trees)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl ProcessTreeSource for FakeSource {
        fn get_process_tree(&self, request: &GetProcessTreeRequest) -> Result<Vec<Value>, String> {
            match request.target {
                ProcessTreeTarget::Template { process_id, .. } => {
                    assert_eq!(process_id.to_string(), "11111111-1111-1111-1111-111111111111");
                }
                ProcessTreeTarget::ProcessValue { process_value_id } => {
                    assert_eq!(
                        process_value_id.to_string(),
                        "22222222-2222-2222-2222-222222222222"
                    );
                }
            }
            Ok(
                vec![
                    serde_json::json!({
                "process_id": "11111111-1111-1111-1111-111111111111",
                "process_name": "Example",
                "process_value_id": "22222222-2222-2222-2222-222222222222",
                "forms": [{
                    "process_value_id": "33333333-3333-3333-3333-333333333333",
                    "form_fields": [{
                        "field_options": [{
                            "process_value_id": "44444444-4444-4444-4444-444444444444"
                        }]
                    }]
                }]
            })
                ]
            )
        }
    }

    #[test]
    fn instance_service_preserves_process_value_ids() {
        let trees = get_process_tree_with(
            &FakeSource,
            &(GetProcessTreeRequest {
                target: ProcessTreeTarget::ProcessValue {
                    process_value_id: "22222222-2222-2222-2222-222222222222".parse().unwrap(),
                },
            })
        ).expect("process tree should be returned");

        assert_eq!(trees.len(), 1);
        assert_eq!(trees[0]["process_name"], "Example");
        assert_eq!(trees[0]["process_value_id"], "22222222-2222-2222-2222-222222222222");
        assert_eq!(
            trees[0]["forms"][0]["process_value_id"],
            "33333333-3333-3333-3333-333333333333"
        );
    }

    #[test]
    fn template_service_removes_process_value_ids_recursively() {
        let trees = get_process_tree_with(
            &FakeSource,
            &(GetProcessTreeRequest {
                target: ProcessTreeTarget::Template {
                    process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                    include_inactive: false,
                },
            })
        ).expect("template process tree should be returned");

        let tree = &trees[0];
        assert!(tree.get("process_value_id").is_none());
        assert!(tree["forms"][0].get("process_value_id").is_none());
        assert!(
            tree["forms"][0]["form_fields"][0]["field_options"][0].get("process_value_id").is_none()
        );
        assert_eq!(tree["process_id"], "11111111-1111-1111-1111-111111111111");
    }

    struct EmptySource;

    impl ProcessTreeSource for EmptySource {
        fn get_process_tree(&self, _request: &GetProcessTreeRequest) -> Result<Vec<Value>, String> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn unknown_process_value_id_returns_an_empty_collection() {
        let trees = get_process_tree_with(
            &EmptySource,
            &(GetProcessTreeRequest {
                target: ProcessTreeTarget::ProcessValue {
                    process_value_id: "22222222-2222-2222-2222-222222222222".parse().unwrap(),
                },
            })
        ).expect("no matching process values is a successful empty result");

        assert!(trees.is_empty());
    }
}
