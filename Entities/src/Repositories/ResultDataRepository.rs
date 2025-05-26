/// This module imports the necessary entities and traits for handling `ResultData` within the repository layer.
///
/// - `ResultData`: The data structure representing result entities.
/// - `IData`: Trait defining the interface for data objects.
/// - `IDataRepository`: Trait defining the repository interface for data access.
/// - `KindOfRepoType`: Enum or type representing different kinds of repository types.
use crate::{
    Data::Result::ResultData,
    Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType},
};
use ::function_name::named;
use serde::{Deserialize, Serialize};
use serde_json::error;

#[repr(C)]
#[derive(Default, Serialize, Deserialize)]
pub struct ResultDataRepository {
    pub result: Option<Box<dyn IData>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ResultDataRepository {}
unsafe impl Sync for ResultDataRepository {}

#[typetag::serde]
impl IDataRepository for ResultDataRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::RESULTREPO
    }

    #[named]
    fn to_json(&self, inner: bool) -> error::Result<String> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ResultDataRepository::".to_string() + function_name!())],
        );

        let result: String;

        if inner {
            result = serde_json::to_string(&self.result)?;
        } else {
            result = serde_json::to_string(&self)?;
        }

        Ok(result)
    }
}

impl ResultDataRepository {
    pub fn new(error: &str) -> Self {
        let mut this = ResultDataRepository::default();
        this.result = Some(Box::new(ResultData::new(error)));
        this
    }
}
