
/// Repository implementation for storing and serializing core data entries.
///
/// This type holds a collection of boxed [`IData`] trait objects and provides
/// an [`IDataRepository`] implementation for identifying the repository kind
/// and converting its contents to JSON.
 
/// Collection of stored core data items.
 
/// Returns the repository type identifier for this repository.
///
/// # Returns
/// [`KindOfRepoType::COREDATAREPO`].
 
/// Serializes the repository or its inner data collection to JSON.
///
/// When `inner` is `true`, only the contained `molgenDbData` collection is
/// serialized. Otherwise, the entire repository structure is serialized.
///
/// # Parameters
/// * `inner` - Determines whether to serialize only the inner collection or
///   the full repository.
///
/// # Returns
/// A `serde_json` result containing the serialized JSON string or an error if
/// serialization fails.
use crate::Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType};
use serde::{Deserialize, Serialize};
use serde_json::error;

#[repr(C)]
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct CoreDataRepository {
    pub molgenDbData: Vec<Box<dyn IData>>,
}

#[typetag::serde]
impl IDataRepository for CoreDataRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::COREDATAREPO
    }

    fn to_json(&self, inner: bool) -> error::Result<String> {
        if inner {
            serde_json::to_string(&self.molgenDbData)
        } else {
            serde_json::to_string(self)
        }
    }
}
