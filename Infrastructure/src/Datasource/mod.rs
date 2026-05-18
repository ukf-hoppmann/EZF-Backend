//! This module provides abstractions and constants for different data sources used in the application,
//! such as databases and file-based sources. It defines configuration file names, utility functions
//! for retrieving configuration paths, and several enums to categorize and manage database operations.
//!
//! # Modules
//! - `Database`: Database-related functionality.
//! - `File`: File-based data source functionality.
//!
//! # Constants
//! - `RECURSIVE_VALUE`, `NO_RECURSIVE_VALUE`, `STEP_NEXT_RECURSIVE_VALUE`: Boolean flags for controlling recursion behavior.
//! - `PLUGIN_CONFIGFILE`, `PLUGIN_CONFIGUSERGROUPFILE`: Filenames for plugin configuration.
//!
//! # Functions
//! - `GetMainConfigPath()`: Returns the main configuration path based on the user's home directory.
//!
//! # Enums
//! - `VerifiedTables`: Represents tables that have been verified for use.
//! - `QueryType`: Enumerates the different types of queries that can be performed.
//! - `WriteToDBType`: Enumerates the different types of write operations to the database.
//! - `KindOfDatabase`: Enumerates the supported kinds of databases.
//!
//! All enums derive common traits for ease of use, including `Debug`, `Default`, `Copy`, `Clone`, `Hash`, `Eq`, and `PartialEq`.
//! They also support string conversion and display via custom derive macros.
pub mod Database;
pub mod File;

use std::path::PathBuf;
use Common::Helper::Functions::getHomeDir;

pub const RECURSIVE_VALUE: bool = true;
pub const NO_RECURSIVE_VALUE: bool = false;
pub const STEP_NEXT_RECURSIVE_VALUE: bool = true;
pub const NO_STEP_NEXT_RECURSIVE_VALUE: bool = false;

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
        QueryFormValueIdByChildFormIdResultData = 0x106,
        QueryProcessValueIdByPatientIdResultData = 0x107,
        QueryProcessValueIdByPatientIdAndProcessIdResultData = 0x108,
        QueryProcessFieldsByFormResultData = 0x109,
        QueryProcessIdByProcessNameResultData = 0x110,
        QueryProcessFormByIdResultData = 0x111,
        QueryFormIdByFormNameResultData = 0x112,
        QueryFormIdByFormValueIdResultData = 0x113,
        QueryFormIdByParentFieldIdResultData = 0x114,
        QueryFieldIdByFieldNameResultData = 0x115,
        QueryFieldIdByFormFormValueResultData = 0x116,
        QueryFieldIdByChildFormIdResultData = 0x117,
        QueryViewResultData = 0x118,
        QueryProcessViewPivotTable = 0x119,
        QueryProcessViewPivotTableCount = 0x120,
        QueryProcessViewPivotColumns = 0x121,
        QueryFieldOptionsResultData = 0x122,
        QueryFieldOptionsByFormIdResultData = 0x123,
        QueryFormFieldOptionsResultData = 0x124,
        // Special ----------------
        QueryChildFormValueResultData = 0x200,
        // Values -----------------
        QueryEnumOptionResultData = 0x220,
        QueryTextValueResultData = 0x221,
        QueryNumberValueResultData = 0x222,
        QueryDatetimeValueResultData = 0x223,
        QueryBooleanValueResultData = 0x224,
        // Initial values -----------------
        QueryInitialCreatedAtByFormValueIdResultData = 0x225,
        QueryInitialCreatedAtByProcessValueIdResultData = 0x226,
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
        InsertOrUpdateFormFieldOptions = 0x150,
        DeactivateEnumValue = 0x200,
        DeactivateDatetimeValue = 0x210,
        DeactivateTextValue = 0x220,
        DeactivateNumberValue = 0x230,
        DeactivateBooleanValue = 0x240,
        DeactivateFormFieldOptions = 0x250,
        InsertProcess = 0x400,
        InsertForm = 0x410,
        InsertField = 0x420,
        InsertEnumOption = 0x430,
        InsertFieldOption = 0x440,
        //InsertFieldOptionValue = 0x450,
        InsertFormField = 0x460,
        InsertProcessForms = 0x470,
        InsertFormFormFields = 0x480,
        UpdateFormFormFields = 0x490,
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
