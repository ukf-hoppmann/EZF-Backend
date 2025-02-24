use crate::Interfaces::{
    IData::IData, IDataRepository::IDataRepository, KindOfDataType, KindOfRepoType,
};
use ::function_name::named;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[repr(C)]
#[derive(Default, Serialize, Deserialize)]
pub struct ConfigRepository {
    pub settingsMap: HashMap<KindOfDataType, Box<dyn IData>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ConfigRepository {}
unsafe impl Sync for ConfigRepository {}

#[typetag::serde]
impl IDataRepository for ConfigRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::CONFIGREPO
    }

    #[named]
    fn to_json(&self) -> Option<String> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ConfigRepository::".to_string() + function_name!())],
        );

        let result = serde_json::to_string(&self);
        if let Ok(json) = result {
            return Some(json);
        }

        None
    }
}
