use super::IData::IData;

pub trait IDataRepository {
    fn getType(&self) -> String;
    fn getData(&self) -> Option<Box<dyn IData>>;
    fn setData(&self, data: Box<dyn IData>);
}
