//! This module provides core data structures and mapping utilities for the EZF-Backend Entities.
//!
//! # Submodules
//! - `ConfigCore`: Configuration core structures.
//! - `Error`: Error handling utilities.
//! - `FieldCore`: Field-related core logic.
//! - `FormCore`: Form-related core logic.
//! - `PatientCore`: Patient-related core logic.
//! - `PersistFormCore`: Persistence logic for forms.
//! - `ProcessCore`: Process-related core logic.
//! - `Result`: Result type definitions.
//! - `UserCore`: User-related core logic.
//! - `UserGroupsConfigCore`: User group configuration logic.
//! - `ViewByProcessCore`: View logic by process.
//!
//! # ConfigMapper
//! The `ConfigMapper` module provides utilities for mapping configuration keys and values.
//!
//! ## Structs
//! - `MappingKey`: Represents a mapping key with a string value.
//!
//! ## Functions
//! - `findKeyfromMapping`: Finds a key in the mapping by its value (case-insensitive).
//! - `findValue`: Finds a value in the mapping by its key.
//! - `find_keys_for_value`: Finds all keys that map to a given value (case-insensitive).
pub mod ConfigCore;
pub mod Error;
pub mod FieldCore;
pub mod FormCore;
pub mod PatientCore;
pub mod PersistFormCore;
pub mod PersistPatientCore;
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
