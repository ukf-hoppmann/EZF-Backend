//! Application boundary for loading the recursive form tree of a process definition.

use serde::{ Deserialize, Serialize };
use serde_json::Value;
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GetTreeByProcessIdRequest {
    pub process_id: Uuid,
    /// Return a reusable template by removing every process-instance value ID.
    pub template: bool,
}

pub(crate) trait ProcessTreeSource: Send + Sync {
    fn get_tree_by_process_id(
        &self,
        request: &GetTreeByProcessIdRequest
    ) -> Result<Vec<Value>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GetTreeByProcessIdError {
    Source(String),
}

impl fmt::Display for GetTreeByProcessIdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for GetTreeByProcessIdError {}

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

pub(crate) fn get_tree_by_process_id_with(
    source: &dyn ProcessTreeSource,
    request: &GetTreeByProcessIdRequest
) -> Result<Vec<Value>, GetTreeByProcessIdError> {
    let mut trees = source
        .get_tree_by_process_id(request)
        .map_err(GetTreeByProcessIdError::Source)?;

    if request.template {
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
        fn get_tree_by_process_id(
            &self,
            request: &GetTreeByProcessIdRequest
        ) -> Result<Vec<Value>, String> {
            assert_eq!(request.process_id.to_string(), "11111111-1111-1111-1111-111111111111");
            Ok(
                vec![
                    serde_json::json!({
                "process_id": request.process_id.to_string(),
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
    fn service_returns_process_trees_from_the_source() {
        let trees = get_tree_by_process_id_with(
            &FakeSource,
            &(GetTreeByProcessIdRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                template: false,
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
    fn template_mode_removes_process_value_ids_recursively() {
        let trees = get_tree_by_process_id_with(
            &FakeSource,
            &(GetTreeByProcessIdRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                template: true,
            })
        ).expect("template process tree should be returned");

        let tree = &trees[0];
        assert!(tree.get("process_value_id").is_none());
        assert!(tree["forms"][0].get("process_value_id").is_none());
        assert!(
            tree["forms"][0]["form_fields"][0]["field_options"][0].get("process_value_id").is_none()
        );
        // Process definition IDs are not process-instance IDs and remain intact.
        assert_eq!(tree["process_id"], "11111111-1111-1111-1111-111111111111");
    }

    struct EmptySource;

    impl ProcessTreeSource for EmptySource {
        fn get_tree_by_process_id(
            &self,
            _request: &GetTreeByProcessIdRequest
        ) -> Result<Vec<Value>, String> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn missing_process_values_are_an_empty_collection() {
        let trees = get_tree_by_process_id_with(
            &EmptySource,
            &(GetTreeByProcessIdRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                template: false,
            })
        ).expect("no matching process values is a successful empty result");

        assert!(trees.is_empty());
    }
}
