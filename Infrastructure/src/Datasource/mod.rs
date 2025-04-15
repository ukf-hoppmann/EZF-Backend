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
        QueryPatientListResultData = 0x2,
        QueryPatientResultData = 0x3,
        // -----------------------
        QueryFormListResultData = 0x100,
        QueryFieldListResultData = 0x101,
        QueryEnumOptionsResultData = 0x102,
        QueryEnumValueResultData = 0x103,
        QueryProcessValueIdResultData = 0x104,
        QueryFormValueIdResultData = 0x105,
        QueryProcessValueIdByPatientIdResultData = 0x106,
        QueryProcessValueIdByPatientIdAndProcessIdResultData = 0x107,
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
        InsertProcessValues = 0x1,
        UpdateProcessValues = 0x2,
        InsertOrUpdateFormValues = 0x3,
        InsertOrUpdateEnumValues = 0x4,
        InsertOrUpdateDatetimeValue = 0x5,
        InsertOrUpdateTextValue = 0x6,
        InsertOrUpdateNumberValue = 0x7,
        InsertOrUpdateBooleanValue = 0x8,

        // -----------------------
        DeactivateEnumValue = 0x100,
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
