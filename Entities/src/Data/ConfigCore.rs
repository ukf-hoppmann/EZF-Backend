use crate::Interfaces::{IData::IData, KindOfDataType};
use serde::{Deserialize, Serialize};
use std::any::Any;
use uuid::Uuid;
use Common::Interfaces::IDynamic::IDynamic;

/*
    This struct is used to store the core information of a patient.
    It will be used to identy a patient and to store the basic information of a patient.
    Genetic data will be linked but stored in a different struct.
*/
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct ConfigCore {
    #[serde(skip)]
    pub id: Uuid,
    pub dbconfig: Common::Database::Sql::Setup::Config,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ConfigCore {}
unsafe impl Sync for ConfigCore {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for ConfigCore {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IData for ConfigCore {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::CoreConfig
    }
}
