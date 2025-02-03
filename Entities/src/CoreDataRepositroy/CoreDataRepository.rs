

pub struct CoreData {
    pub molgenDbData: Vec<PatientCore>,

}

impl IData for CoreData {
    fn getType() -> DataType {
        return DataType::CoreData;
    }
}