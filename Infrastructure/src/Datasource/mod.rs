use std::path::PathBuf;
use Common::Helper::Functions::getHomeDir;

pub mod Database;
pub mod File;

pub const PLUGIN_CONFIGFILE: &'static str = "config.json";

pub(crate) fn GetMainConfigPath() -> PathBuf {
    let mut path = PathBuf::from(getHomeDir());
    path.push("deployment");
    path
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum QueryType {
        #[default]
        Unknown = 0x0,
        QueryUser = 0x1,
        QueryPatientResultData = 0x2,
        QueryPatientIdentifierResultData = 0x3,
        QueryPatientIdentifierListResultData = 0x4,
        // -----------------------
        QueryFormListResultData = 0x100,
        QueryFieldListResultData = 0x101,
        QueryEnumOptionsResultData = 0x102,
        QueryEnumValueResultData = 0x103,
        QueryProcessValueIdResultData = 0x104,
        QueryFormValueIdResultData = 0x105,
        QueryProcessValueIdByPatientIdResultData = 0x106,
        QueryProcessValueIdByPatientIdAndProcessIdResultData = 0x107,
        QueryProcessIdByProcessNameResultData = 0x108,
        QueryFormIdByFormNameResultData = 0x109,
        QueryFieldIdByFieldNameResultData = 0x10A,
        // Values ----------------
        QueryEnumOptionResultData = 0x200,
        QueryTextValueResultData = 0x201,
        QueryNumberValueResultData = 0x202,
        QueryDatetimeValueResultData = 0x203,
        QueryBooleanValueResultData = 0x204,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum WriteToDBType {
        #[default]
        Unknown = 0x0,
        // General -------------------------------
        InsertUser = 0x1,
        UpdateUser = 0x2,
        InsertPatient = 0x3,
        UpdatePatient = 0x4,
        InsertPatientIdentifier = 0x5,
        UpdatePatientIdentifier = 0x6,
        // Process Tracker -----------------------
        InsertProcessValues = 0x10,
        UpdateProcessValues = 0x20,
        InsertFormValues = 0x30,
        UpdateFormValues = 0x40,
        InsertOrUpdateEnumValues = 0x50,
        InsertOrUpdateDatetimeValue = 0x60,
        InsertOrUpdateTextValue = 0x70,
        InsertOrUpdateNumberValue = 0x80,
        InsertOrUpdateBooleanValue = 0x90,
        DeactivateEnumValue = 0x100,
        InsertProcess = 0x110,
        InsertForm = 0x120,
        InsertField = 0x130,
        InsertEnumOption = 0x140,
        InsertFormField = 0x150,
        InsertProcessForms = 0x160,
            // Activation ---------------------------
        ActivateProcessForms = 0x170,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfDatabase {
        OnkoStar = 0x1,
        #[default]
        MolgenDB = 0x2,
    }
}
