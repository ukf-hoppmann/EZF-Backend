/// Imports necessary traits and types for the `ConfigRepository`:
/// - `IData` and `IDataRepository` traits for data abstraction.
/// - `KindOfDataType` and `KindOfRepoType` enums for specifying data and repository types.
use crate::Interfaces::{
    IData::IData, IDataRepository::IDataRepository, KindOfDataType, KindOfRepoType,
};
use ::function_name::named;
use serde::{Deserialize, Serialize};
use serde_json::error;
use std::collections::HashMap;

#[repr(C)]
#[derive(Default, Serialize, Deserialize)]
pub struct ConfigUserGroupRepository {
    pub settingsMap: HashMap<KindOfDataType, Box<dyn IData>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ConfigUserGroupRepository {}
unsafe impl Sync for ConfigUserGroupRepository {}

#[typetag::serde]
impl IDataRepository for ConfigUserGroupRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::CONFIGUSERGROUPREPO
    }

    #[named]
    fn to_json(&self, inner: bool) -> error::Result<String> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ConfigRepository::".to_string() + function_name!())],
        );

        let result: String;

        if inner {
            result = serde_json::to_string(&self.settingsMap)?;
        } else {
            result = serde_json::to_string(&self)?;
        }

        Ok(result)
    }
}
