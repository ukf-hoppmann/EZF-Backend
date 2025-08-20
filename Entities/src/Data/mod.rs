/// Provides core data structures and utility functions for mapping and searching within
/// a `HashMap<MappingKey, String>`. Includes modules for various core entities and error handling.
///
/// # Modules
/// - `ConfigCore`: Configuration-related core logic.
/// - `Error`: Error types and handling.
/// - `FieldCore`: Field-related core logic.
/// - `FormCore`: Form-related core logic.
/// - `PatientCore`: Patient-related core logic.
/// - `ProcessCore`: Process-related core logic.
/// - `Result`: Result types.
/// - `UserCore`: User-related core logic.
/// - `UserGroupConfigCore`: User group configuration logic.
///
/// # Structs
/// - [`MappingKey`]: A wrapper around a `String` used as a key in mappings.
///
/// # Functions
/// - [`findKeyfromMapping`]: Finds the key in the mapping whose value matches the given string (case-insensitive).
/// - [`findValue`]: Finds the value in the mapping whose key matches the given function name.
/// - [`find_keys_for_value`]: Finds all keys in the mapping whose value matches the given string (case-insensitive).
pub mod ConfigCore;
pub mod Error;
pub mod FieldCore;
pub mod FormCore;
pub mod PatientCore;
pub mod ProcessCore;
pub mod Result;
pub mod UserCore;
pub mod UserGroupsConfigCore;
pub mod ViewByProcessCore;

pub mod ConfigMapper {
    use serde::{Deserialize, Serialize};
    use std::collections::HashMap;
    use Common::Helper::Functions::to_static_str;

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct MappingKey {
        pub key: String,
    }

    pub fn findKeyfromMapping(
        value: &str,
        searchmap: &HashMap<MappingKey, String>,
    ) -> Option<&'static str> {
        let indexOption = searchmap
            .iter()
            .enumerate()
            .find(|&r| r.1 .1.eq(value.to_lowercase().as_str()));

        if let Some(index) = indexOption {
            let key = index.1 .0.key.clone();
            return Some(to_static_str(key));
        }

        None
    }

    pub fn findValue(
        functionname: &str,
        searchmap: &HashMap<MappingKey, String>,
    ) -> Option<&'static str> {
        let result = searchmap.iter().find_map(|(key, val)| {
            if key.key.eq(functionname) {
                Some(to_static_str(val.clone()))
            } else {
                None
            }
        });

        result
    }

    pub(crate) fn find_keys_for_value<'a>(
        map: &'a HashMap<MappingKey, String>,
        value: &str,
    ) -> Vec<&'a MappingKey> {
        map.iter()
            .filter_map(|(key, val)| {
                if val.to_lowercase().eq(value.to_lowercase().as_str()) {
                    Some(key)
                } else {
                    None
                }
            })
            .collect()
    }
}
