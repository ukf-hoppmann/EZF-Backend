use crate::Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType};
use serde::{Deserialize, Serialize};
use serde_json::error;

#[repr(C)]
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct PersistDataRepository {
    pub persistence: Option<Box<dyn IData>>,
}

#[typetag::serde]
impl IDataRepository for PersistDataRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::PERSISTREPO
    }

    fn to_json(&self, inner: bool) -> error::Result<String> {
        match (inner, self.persistence.as_ref()) {
            (true, Some(persistence)) => persistence.to_json(),
            (true, None) => serde_json::to_string(&self.persistence),
            (false, _) => serde_json::to_string(self),
        }
    }
}
