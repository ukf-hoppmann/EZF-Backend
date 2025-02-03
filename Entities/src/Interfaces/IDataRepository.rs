use super::IData::IData;

pub trait IDataRepository {
    fn getType() -> String;
    fn getData() -> Box<dyn IData>;
    fn setData(data: Box<dyn IData>);
}