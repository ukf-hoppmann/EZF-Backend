use serde::{ Deserialize, Serialize };

pub mod IData;
pub mod IDataRepository;

#[derive(Debug, Default, Serialize, Deserialize, Clone, Hash, Eq, PartialEq)]
pub enum KindOfDataType {
    #[default]
    Unknown = 0x0,
    PatientCore = 0x1,
    ConfigCore = 0x2,
    UserGroupsConfigCore = 0x3,
    Process = 0x10,
    Form = 0x11,
    Fieldextension = 0x12,
    ViewByProcess = 0x13,
    ResultData = 0x20,
    PersistData = 0x21,
    Error = 0x100,
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfRepoType {
        #[default]
        Unknown = 0x0,
        COREDATAREPO = 0x1,
        CONFIGREPO = 0x2,
        CONFIGUSERGROUPREPO = 0x3,
        PANELREPO = 0x4,
        ERRORREPO = 0x5,
        RESULTREPO = 0x6,
        PERSISTREPO = 0x7,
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
        TABLEROWCOUNT = 0x5,
        PROCESSLISTTEMPLATES = 0x6,
        PROCESSLISTBYPATIENTID = 0x7,
        FORMLISTBYPROCESSID = 0x8,
        FORMFIELDSBYFORMID = 0x9,
        RECURSIVEFORMFIELDSBYFORMID = 0x10,
        FORMBYPATIENTID = 0x11,
        RECURSIVEFORMBYPATIENTID = 0x12,
        VIEWBYPROCESSIDROWCOUNT = 0x13,
        VIEWBYPROCESSID = 0x14,
        FIELDEXTENSION = 0x15,
        // Export ---------------
        DATASETEXPORTER = 0x20,
        // Import ---------------
        DATASETIMPORTER = 0x30,
        PROCSSTEMPLATEIMPORTER = 0x31,
        // for debugging ----------
        PERSISTALLPATIENTSFORANALYSIS = 0x200,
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
