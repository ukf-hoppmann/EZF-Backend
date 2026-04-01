/// This module provides abstractions and utilities for handling different data sources,
/// including database and file-based sources. It defines constants for configuration file names,
/// functions for retrieving configuration paths, and enums representing query and write operations,
/// as well as supported database types.
///
/// # Modules
/// - `Database`: Database-related functionality.
/// - `File`: File-based data source functionality.
///
/// # Constants
/// - `PLUGIN_CONFIGFILE`: Name of the main plugin configuration file.
/// - `PLUGIN_CONFIGUSERGROUPFILE`: Name of the user group configuration file.
///
/// # Functions
/// - `GetMainConfigPath`: Returns the main configuration path as a `PathBuf`.
///
/// # Enums
/// - `QueryType`: Represents the different types of queries that can be performed.
/// - `WriteToDBType`: Represents the different types of write operations to the database.
/// - `KindOfDatabase`: Represents the supported kinds of databases.
use std::path::PathBuf;
use Common::Helper::Functions::getHomeDir;

pub mod Database;
pub mod File;

pub const PLUGIN_CONFIGFILE: &'static str = "config.json";
pub const PLUGIN_CONFIGUSERGROUPFILE: &'static str = "config_groupusers.json";

pub(crate) fn GetMainConfigPath() -> PathBuf {
    let mut path = PathBuf::from(getHomeDir());
    path.push("deployment");
    path
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum VerifiedTables {
        #[default]
        PATIENTS = 0x1,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum QueryType {
        #[default]
        Unknown = 0x0,
        QueryUserById = 0x1,
        QueryUserByName = 0x2,
        QueryPatientRowResultData = 0x3,
        QueryPatientRowCountResultData = 0x4,
        // -----------------------
        QueryPatientResultData = 0x10,
        QueryPatientIdentifierResultData = 0x11,
        QueryPatientIdentifierListResultData = 0x12,
        // -----------------------
        QueryFormListByProcessIdResultData = 0x100,
        QueryFormListByFormIdResultData = 0x101,
        QueryFieldListResultData = 0x102,
        QueryEnumOptionsResultData = 0x103,
        QueryProcessValueIdResultData = 0x104,
        QueryFormValueIdResultData = 0x105,
        QueryProcessValueIdByPatientIdResultData = 0x106,
        QueryProcessValueIdByPatientIdAndProcessIdResultData = 0x107,
        QueryProcessFieldsByFormResultData = 0x108,
        QueryProcessIdByProcessNameResultData = 0x109,
        QueryProcessFormByIdResultData = 0x110,
        QueryFormIdByFormNameResultData = 0x111,
        QueryFormIdByFormValueIdResultData = 0x112,
        QueryFieldIdByFieldNameResultData = 0x113,
        QueryViewResultData = 0x114,
        QueryProcessViewPivotTable = 0x115,
        QueryProcessViewPivotTableCount = 0x116,
        QueryProcessViewPivotColumns = 0x117,
        QueryFieldOptionsByFieldIdResultData = 0x118,
        QueryFieldOptionsByFormIdResultData = 0x119,
        // Values ----------------
        QueryChildFormValueResultData = 0x200,
        // ***************************
        QueryEnumOptionResultData = 0x220,
        QueryTextValueResultData = 0x221,
        QueryNumberValueResultData = 0x222,
        QueryDatetimeValueResultData = 0x223,
        QueryBooleanValueResultData = 0x224,
        QueryFieldOptionResultData = 0x225,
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
        InsertFormValuesById = 0x40,
        UpdateFormValues = 0x50,
        InsertFormFormValues = 0x60,
        UpdateFormFormValues = 0x70,
        InsertOrUpdateEnumValue = 0x100,
        InsertOrUpdateDatetimeValue = 0x110,
        InsertOrUpdateTextValue = 0x120,
        InsertOrUpdateNumberValue = 0x130,
        InsertOrUpdateBooleanValue = 0x140,
        InsertOrUpdateFormFieldOptionsValue = 0x150,
        DeactivateEnumValue = 0x200,
        DeactivateDatetimeValue = 0x210,
        DeactivateTextValue = 0x220,
        DeactivateNumberValue = 0x230,
        DeactivateBooleanValue = 0x240,
        DeactivateFormFieldOptionsValue = 0x250,
        InsertProcess = 0x400,
        InsertForm = 0x410,
        InsertField = 0x420,
        InsertEnumOption = 0x430,
        InsertFieldOption = 0x440,
        InsertFormField = 0x450,
        InsertProcessForms = 0x460,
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
