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
        QueryFormValueResultData = 0x103,
        QueryEnumValueResultData = 0x104,
        QueryFormValueIdResultData = 0x105,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum WriteToDBType {
        #[default]
        Unknown = 0x0,
        InsertOrUpdateFormValues = 0x1,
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
