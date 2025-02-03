
/*
    This struct is used to store the core information of a patient.
    It will be used to identy a patient and to store the basic information of a patient.
    Genetic data will be linked but stored in a different struct.

*/
pub struct PatientCore {
    pub id: uuid,
    pub first_name: String,
    pub last_name: String,
    pub sex: Sex,
    pub identifiers: Vec<Identifier>,
    pub date_of_birth: DateTime,
}


pub enum Sex {
    male,
    female,
    unknown,
}

pub struct Identifier {
    pub id: uuid,
    pub identifierType: String,
    pub value: String,
}

