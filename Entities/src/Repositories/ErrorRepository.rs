/// Imports necessary modules and traits for the `ErrorRepository`.
///
/// - `ErrorData` from `Data::Error`: Represents error-related data structures.
/// - `IData` and `IDataRepository` from `Interfaces`: Traits for data abstraction and repository patterns.
/// - `KindOfRepoType` from `Interfaces`: Enum or type representing different repository kinds.
use crate::{
    Data::Error::ErrorData,
    Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType},
};
use ::function_name::named;
use serde::{Deserialize, Serialize};
use serde_json::error;

#[repr(C)]
#[derive(Default, Serialize, Deserialize)]
pub struct ErrorRepository {
    pub error: Option<Box<dyn IData>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ErrorRepository {}
unsafe impl Sync for ErrorRepository {}

#[typetag::serde]
impl IDataRepository for ErrorRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::ERRORREPO
    }

    #[named]
    fn to_json(&self, inner: bool) -> error::Result<String> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ErrorRepository::".to_string() + function_name!())],
        );

        let result: String;

        if inner {
            result = serde_json::to_string(&self.error)?;
        } else {
            result = serde_json::to_string(&self)?;
        }

        Ok(result)
    }
}

impl ErrorRepository {
    pub fn new(msg: &str, detail: Option<&String>) -> Self {
        let mut this = ErrorRepository::default();
        this.error = Some(Box::new(ErrorData::new(
            &format!(
                "{} on {}.",
                msg,
                chrono::Utc::now()
                    .format("%Y-%m-%dT%H:%M:%S UTC")
                    .to_string()
            ),
            detail,
        )));
        this
    }
}
