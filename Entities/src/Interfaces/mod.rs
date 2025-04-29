use serde::{Deserialize, Serialize};

pub mod IData;
pub mod IDataRepository;

#[derive(Debug, Default, Serialize, Deserialize, Clone, Hash, Eq, PartialEq)]
pub enum KindOfDataType {
    #[default]
    Unknown = 0x0,
    PatientData = 0x1,
    GeneticData = 0x2,
    UserData = 0x3,
    SampleData = 0x4,
    CoreData = 0x5,
    CoreConfig = 0x6,
    ProcessCoreData = 0x7,
    ProcessData = 0x8,
    FormData = 0x9,
    ResultData = 0xa,
    Error = 0x100,
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfRepoType {
        #[default]
        Unknown = 0x0,
        COREDATAREPO = 0x1,
        CONFIGREPO = 0x2,
        PANELREPO = 0x3,
        ERRORREPO = 0x4,
        RESULTREPO = 0x5,
        TESTREPO = 0x100,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfUserFunction {
        #[default]
        Unknown = 0x0,
        CONFIGURATION = 0x1,
        SINGLEUSER = 0x2,
        SINGLEPATIENT = 0x3,
        PATIENTLIST = 0x4,
        PROCESSLISTTEMPLATES = 0x5,
        PROCESSLISTBYPATIENTID = 0x6,
        FORMLISTBYPROCESSID = 0x7,
        FORMFIELDSBYFORMID = 0x8,
        // ----------------------
        FORMBYPATIENTID = 0x10,
        // loader ---------------
        PROCSSTEMPLATELOADER = 0x20,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfDataAccessType {
        #[default]
        Unknown = 0x0,
        FILES = 0x1,
        DATABASE = 0x2,
    }
}
