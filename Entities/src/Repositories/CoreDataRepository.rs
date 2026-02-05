/// Imports necessary traits and types from the `Interfaces` module:
/// - `IData` from `IData`
/// - `IDataRepository` from `IDataRepository`
/// - `KindOfRepoType`
///
/// These imports are used to define and implement repository functionality for Core Data operations.
use crate::Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType};
use serde::{Deserialize, Serialize};
use serde_json::error;

#[repr(C)]
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct CoreDataRepository {
    pub molgenDbData: Vec<Box<dyn IData>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for CoreDataRepository {}
unsafe impl Sync for CoreDataRepository {}

#[typetag::serde]
impl IDataRepository for CoreDataRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::COREDATAREPO
    }

    fn to_json(&self, inner: bool) -> error::Result<String> {
        let result: String;

        if inner {
            result = serde_json::to_string(&self.molgenDbData)?;
        } else {
            result = serde_json::to_string(&self)?;
        }

        Ok(result)
    }
}
