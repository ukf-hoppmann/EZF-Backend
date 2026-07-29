/// # ConfigMapper Module
///
/// Provides utilities for mapping and searching configuration keys and values in a HashMap.
/// This module offers both memory-efficient borrowed reference versions and owned value versions
/// of lookup functions.
///
/// ## Types
///
/// - [`MappingKey`]: A hashable, comparable struct that wraps a configuration key string.
///
/// ## Functions
///
/// ### Zero-Allocation Search Functions
///
/// - [`find_key_from_mapping`]: Searches for a mapping key by value (case-insensitive) and returns a borrowed string reference.
/// - [`find_value`]: Searches for a mapped value by function name and returns a borrowed string reference.
/// - [`find_keys_for_value`]: Finds all mapping keys associated with a given value (case-insensitive).
///
/// ### Owned Value Search Functions
///
/// - [`findKeyfromMapping`]: Wrapper around [`find_key_from_mapping`] that returns an owned `String`.
/// - [`findValue`]: Wrapper around [`find_value`] that returns an owned `String`.
///
/// ## Examples
///
/// ```ignore
/// use std::collections::HashMap;
///
/// let mut map = HashMap::new();
/// map.insert(MappingKey { key: "config1".to_string() }, "value1".to_string());
///
/// // Zero-allocation search
/// if let Some(key) = find_value("config1", &map) {
///     println!("Found: {}", key);
/// }
///
/// // Owned search
/// if let Some(key) = findValue("config1", &map) {
///     println!("Found: {}", key);
/// }
/// ```
pub mod ConfigCore;
pub mod Error;
pub mod FieldCore;
pub mod FieldExtensions;
pub mod FormCore;
pub mod PatientCore;
pub mod PersistCore;
pub mod ProcessCore;
pub mod Result;
pub mod SnvLoad;
pub mod UserCore;
pub mod ViewByProcessCore;

pub mod ConfigMapper {
    use serde::{ Deserialize, Serialize };
    use std::collections::HashMap;

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct MappingKey {
        pub key: String,
    }

    /// Finds a mapping key by value without allocating or leaking memory.
    pub fn find_key_from_mapping<'a>(
        value: &str,
        searchmap: &'a HashMap<MappingKey, String>
    ) -> Option<&'a str> {
        searchmap
            .iter()
            .find_map(|(key, val)| { val.eq_ignore_ascii_case(value).then_some(key.key.as_str()) })
    }

    /// Finds a mapped value by function name without allocating or leaking memory.
    pub fn find_value<'a>(
        functionname: &str,
        searchmap: &'a HashMap<MappingKey, String>
    ) -> Option<&'a str> {
        searchmap.iter().find_map(|(key, val)| (key.key == functionname).then_some(val.as_str()))
    }

    pub fn findKeyfromMapping(
        value: &str,
        searchmap: &HashMap<MappingKey, String>
    ) -> Option<String> {
        find_key_from_mapping(value, searchmap).map(|key| key.to_owned())
    }

    pub fn findValue(
        functionname: &str,
        searchmap: &HashMap<MappingKey, String>
    ) -> Option<String> {
        find_value(functionname, searchmap).map(|value| value.to_owned())
    }

    pub(crate) fn find_keys_for_value<'a>(
        map: &'a HashMap<MappingKey, String>,
        value: &str
    ) -> Vec<&'a MappingKey> {
        map.iter()
            .filter_map(|(key, val)| val.eq_ignore_ascii_case(value).then_some(key))
            .collect()
    }
}
