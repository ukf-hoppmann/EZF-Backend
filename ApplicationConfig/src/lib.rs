#![allow(non_snake_case)]
//! Application-level configuration contracts and process-wide startup state.
//!
//! This crate intentionally contains configuration types rather than domain entities.
//! It is consumed by the composition root, API, and infrastructure layers without creating
//! dependencies from shared infrastructure helpers back into domain-specific layers.

use serde::{ Deserialize, Serialize };
use std::collections::HashMap;
use std::sync::OnceLock;

/// Primary runtime/application configuration loaded from `deployment/config.json`.
#[derive(Default, Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct MainConfig {
    #[serde(with = "vectorize")]
    pub authorization_lists: HashMap<MappingKey, String>,
    pub allowedOrigins: Vec<String>,
    pub servicelocation: String,
    pub deploymentlocation: String,
    pub loglevel: String,
    pub domain: Option<String>,
    pub secureCookie: bool,
    pub httpOnlyCookie: bool,
    pub cookieExpireSeconds: i64,
    pub baseUrlExtension: Option<String>,
    pub preferredidp: Option<String>,
    pub oiidentitysource: String,
    pub oiallowinsecuretls: bool,
    pub oisidkey: String,
    pub oisecretkeys: String,
    pub oiuserkeys: String,
    pub oiusergroupkeys: String,
    pub oildapconfigurationendpoint: String,
    pub oikeycloakbase: String,
    pub oirealm: String,
    pub oiclientid: String,
    pub oiclientsecret: String,
    pub oiredirectendpoint: String,
    pub oiuserinfo: String,
    pub oilogoutendpoint: String,
    pub oiauthendpoint: String,
    pub oikeycloaktokenendpoint: String,
    pub oildaptokenendpoint: String,
    pub loginurl: String,
    pub redirectafterlogin: String,
    pub systemuser: String,
}

impl MainConfig {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

/// Hashable authorization/resource mapping key from application configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MappingKey {
    pub key: String,
}

/// Finds the configuration key associated with a value, ignoring ASCII case.
pub fn find_key_from_mapping<'a>(
    value: &str,
    searchmap: &'a HashMap<MappingKey, String>
) -> Option<&'a str> {
    searchmap
        .iter()
        .find_map(|(key, val)| val.eq_ignore_ascii_case(value).then_some(key.key.as_str()))
}

/// Finds a configuration value by key.
pub fn find_value<'a>(key: &str, searchmap: &'a HashMap<MappingKey, String>) -> Option<&'a str> {
    searchmap.iter().find_map(|(candidate, value)| (candidate.key == key).then_some(value.as_str()))
}

/// Finds all mapping keys associated with a value, ignoring ASCII case.
pub fn find_keys_for_value<'a>(
    map: &'a HashMap<MappingKey, String>,
    value: &str
) -> Vec<&'a MappingKey> {
    map.iter()
        .filter_map(|(key, val)| val.eq_ignore_ascii_case(value).then_some(key))
        .collect()
}

/// Owned-value wrapper retained for callers that need allocation.
#[allow(non_snake_case)]
pub fn findKeyfromMapping(value: &str, searchmap: &HashMap<MappingKey, String>) -> Option<String> {
    find_key_from_mapping(value, searchmap).map(ToOwned::to_owned)
}

/// Owned-value wrapper retained for callers that need allocation.
#[allow(non_snake_case)]
pub fn findValue(key: &str, searchmap: &HashMap<MappingKey, String>) -> Option<String> {
    find_value(key, searchmap).map(ToOwned::to_owned)
}

/// One-time process configuration storage populated by the composition root during startup.
pub mod MainConfigFactory {
    use super::*;

    static INSTANCE: OnceLock<MainConfig> = OnceLock::new();

    /// Initializes the process configuration once.
    pub fn create_instance(config: &MainConfig) {
        let _ = INSTANCE.set(config.clone());
    }

    /// Retrieves the initialized configuration when startup has completed.
    pub fn try_get_config() -> Option<MainConfig> {
        INSTANCE.get().cloned()
    }

    /// Retrieves the initialized configuration or a default value before startup.
    pub fn get_config() -> MainConfig {
        try_get_config().unwrap_or_default()
    }
}

/// Returns the configured backend home directory.
pub fn home_dir() -> String {
    std::env::var("EZFBACKEND_HOME").unwrap_or_default()
}

/// Returns the default plugin deployment directory for the current build profile.
pub fn plugin_root_dir() -> String {
    let mut path = std::path::PathBuf::from(home_dir());
    path.push("deployment");
    #[cfg(debug_assertions)]
    path.push("debug");
    #[cfg(not(debug_assertions))]
    path.push("release");
    path.push("plugins");
    path.to_string_lossy().into_owned()
}

mod vectorize {
    use serde::{ Deserialize, Deserializer, Serialize, Serializer };
    use std::iter::FromIterator;

    pub fn serialize<'a, T, K, V, S>(target: T, serializer: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
            T: IntoIterator<Item = (&'a K, &'a V)>,
            K: Serialize + 'a,
            V: Serialize + 'a
    {
        let container: Vec<_> = target.into_iter().collect();
        serde::Serialize::serialize(&container, serializer)
    }

    pub fn deserialize<'de, T, K, V, D>(deserializer: D) -> Result<T, D::Error>
        where
            D: Deserializer<'de>,
            T: FromIterator<(K, V)>,
            K: Deserialize<'de>,
            V: Deserialize<'de>
    {
        let container = Vec::<(K, V)>::deserialize(deserializer)?;
        Ok(T::from_iter(container))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorization_mapping_round_trips_through_json() {
        let mut config = MainConfig::default();
        config.authorization_lists.insert(
            MappingKey { key: "/getPatientList".to_owned() },
            "WhiteList".to_owned()
        );

        let json = config.to_json().expect("configuration must serialize");
        let decoded: MainConfig = serde_json
            ::from_str(&json)
            .expect("configuration must deserialize");

        assert_eq!(decoded, config);
    }

    #[test]
    fn plugin_root_dir_has_expected_deployment_segments() {
        let path = plugin_root_dir();
        assert!(
            path.ends_with("deployment/debug/plugins") ||
                path.ends_with("deployment/release/plugins")
        );
    }
}
