use crate::Interfaces::{IData::IData, IDataRepository::IDataRepository};

struct DataRepository {}

impl IDataRepository for DataRepository {
    fn getType(&self) -> String {
        "DataRepository".to_string()
    }

    fn getData(&self) -> Option<Box<dyn IData>> {
        None
    }
}

impl DataRepository {
    pub fn new() -> DataRepository {
        DataRepository {}
    }
}
