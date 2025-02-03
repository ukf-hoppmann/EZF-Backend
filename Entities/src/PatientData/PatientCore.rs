
/*
    This struct is used to store the core information of a patient.
    It will be used to identy a patient and to store the basic information of a patient.
    Genetic data will be stored in a different struct.

*/
pub struct PatientCore {
    pub id: i32,
    pub first_name: String,
    pub last_name: String,
    pub sex: Sex,
    pub identifiers: Vec<Identifier>,
    pub date_of_birth: DateTime,
}

impl IData for PatientCore {
    fn getType() -> DataType {
        return DataType::PatientData;
    }
}


pub enum Sex {
    male,
    female,
    unknown,
}


pub struct Identifier {
    pub id: i32,
    pub identifierType: String,
    pub value: String,
}

