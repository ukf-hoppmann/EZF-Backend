
pub trait IData {
    fn getType(&self) -> DataType;
}




pub enum DataType {
    PatientData,
    GeneticData,
    UserData,
    SampleData,
    CoreData,
}