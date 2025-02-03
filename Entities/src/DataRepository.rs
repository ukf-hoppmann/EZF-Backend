use crate::Interfaces::{IData::IData, IDataRepository::IDataRepository};

pub(crate) struct DataRepository {}

impl IDataRepository for DataRepository {
    fn setData(&self, data: Box<dyn IData>) {
        todo!()
    }

    fn getType(&self) -> String {
        todo!()
    }

    fn getData(&self) -> Option<Box<dyn IData>> {
        todo!()
    }
}

impl DataRepository {
    pub fn new() -> DataRepository {
        DataRepository {}
    }
}
