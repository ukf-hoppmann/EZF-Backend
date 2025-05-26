/// Imports the `Deserialize` and `Serialize` traits from the `serde` crate,
/// enabling serialization and deserialization of data structures.
use serde::{Deserialize, Serialize};
use serde_json::error;

use crate::Interfaces::{IDataRepository::IDataRepository, KindOfRepoType};

#[repr(C)]
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct TestRepository {}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for TestRepository {}
unsafe impl Sync for TestRepository {}

#[typetag::serde]
impl IDataRepository for TestRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::TESTREPO
    }

    fn to_json(&self, _inner: bool) -> error::Result<String> {
        Ok("Database connected but no data read!".to_string())
    }
}
