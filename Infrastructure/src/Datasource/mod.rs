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
        QueryPatientlist = 0x1,
        QuerySinglePatient = 0x2,
        // -----------------------
        QueryPatientProcessForm = 0x100,
        QueryPatientProcessFormFields = 0x101,
        QueryEnumOptionsList = 0x102,
        QueryValue = 0x103,
        QueryUser = 0x104,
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
