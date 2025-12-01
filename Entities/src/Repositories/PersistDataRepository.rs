/// Represents a repository for persisting data, implementing the `IDataRepository` trait.
///
/// # Fields
///
/// * `persistence` - An optional boxed trait object implementing `IData`, representing the underlying persistence mechanism.
///
/// # Safety
///
/// This struct is marked as `Send` and `Sync` via unsafe implementations, allowing it to be safely shared and transferred across threads.
///
/// # Serialization
///
/// This struct derives `Serialize` and `Deserialize` for (de)serialization support, and uses `typetag` for trait object serialization.
///
/// # Trait Implementations
///
/// Implements the `IDataRepository` trait, providing methods to get the repository type and serialize the repository or its inner persistence object to JSON.
///
/// # Example
///
/// ```rust
/// let repo = PersistDataRepository::default();
/// let json = repo.to_json(false).unwrap();
/// ```
use crate::Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType};
use ::function_name::named;
use serde::{Deserialize, Serialize};
use serde_json::error;

#[repr(C)]
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct PersistDataRepository {
    pub persistence: Option<Box<dyn IData>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for PersistDataRepository {}
unsafe impl Sync for PersistDataRepository {}

#[typetag::serde]
impl IDataRepository for PersistDataRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::PERSISTREPO
    }

    #[named]
    fn to_json(&self, inner: bool) -> error::Result<String> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("PersistDataRepository::".to_string() + function_name!())],
        );

        let result: String;

        if inner {
            result = serde_json::to_string(&self.persistence)?;
        } else {
            result = serde_json::to_string(&self)?;
        }

        Ok(result)
    }
}
