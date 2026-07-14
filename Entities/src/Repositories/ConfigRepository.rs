/// A repository for storing and managing configuration settings.
///
/// `ConfigRepository` implements the `IDataRepository` interface and provides
/// a key-value store for configuration data, where keys are of type `KindOfDataType`
/// and values are boxed implementations of the `IData` interface.
///
/// # Fields
///
/// * `settingsMap` - A `HashMap` that maps `KindOfDataType` keys to boxed `IData` trait objects,
///                   allowing for dynamic dispatch of different data types.
///
/// # Traits
///
/// This struct implements:
/// * `Default` - Creates an empty `ConfigRepository` with an empty `settingsMap`.
/// * `Serialize` / `Deserialize` - Enables JSON serialization and deserialization via `serde`.
/// * `IDataRepository` - Provides repository-specific functionality.
///
/// # Examples
///
/// ```rust
/// let config_repo = ConfigRepository::default();
/// assert_eq!(config_repo.getType(), KindOfRepoType::CONFIGREPO);
/// ```
use crate::Interfaces::{
    IData::IData,
    IDataRepository::IDataRepository,
    KindOfDataType,
    KindOfRepoType,
};
use serde::{ Deserialize, Serialize };
use serde_json::error;
use std::collections::HashMap;

#[repr(C)]
#[derive(Default, Serialize, Deserialize)]
pub struct ConfigRepository {
    pub settingsMap: HashMap<KindOfDataType, Box<dyn IData>>,
}

#[typetag::serde]
impl IDataRepository for ConfigRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::CONFIGREPO
    }

    fn to_json(&self, inner: bool) -> error::Result<String> {
        if inner { serde_json::to_string(&self.settingsMap) } else { serde_json::to_string(self) }
    }
}
