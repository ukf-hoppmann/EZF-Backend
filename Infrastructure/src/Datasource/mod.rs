//! # Datasource Module
//!
//! This module provides the core data source abstractions and types used throughout the infrastructure layer.
//! It includes submodules for database and file based data sources, as well as shared enumerations and constants.
//!
//! ## Submodules
//!
//! - [`Database`] - Database related data source implementations
//! - [`File`] - File based data source implementations
//!
//! ## Constants
//!
//! - [`RECURSIVE_VALUE`] - Indicates recursive behavior is enabled
//! - [`NO_RECURSIVE_VALUE`] - Indicates recursive behavior is disabled
//! - [`STEP_NEXT_RECURSIVE_VALUE`] - Indicates stepping to the next recursive level is enabled
//! - [`NO_STEP_NEXT_RECURSIVE_VALUE`] - Indicates stepping to the next recursive level is disabled
//! - [`PLUGIN_CONFIGFILE`] - Default filename for plugin configuration (`config.json`)
//! - [`PLUGIN_CONFIGUSERGROUPFILE`] - Default filename for plugin user group configuration (`config_groupusers.json`)
//!
//! ## Enumerations
//!
//! ### [`VerifiedTables`]
//! Represents the set of verified database tables available for operations.
//!
//! ### [`QueryType`]
//! Enumerates all supported database query types, covering user, patient, process, form,
//! field, and value related queries. Each variant is assigned a unique `u32` discriminant.
//!
//! ### [`WriteToDBType`]
//! Enumerates all supported database write operations, including inserts, updates,
//! and deactivation operations for users, patients, processes, forms, fields, and values.
//! Each variant is assigned a unique `u32` discriminant.
//!
//! ### [`KindOfDatabase`]
//! Distinguishes between supported database backends:
//! - `OnkoStar` - The OnkoStar database system
//! - `MolgenDB` - The MolgenDB database system (default)
//!
//! ## Macros
//!
//! ### `impl_display_and_from_str`
//! An internal macro that automatically implements [`fmt::Display`] and [`std::str::FromStr`]
//! for a given enum. The `Display` implementation uses the variant name as its string representation,
//! and the `FromStr` implementation performs case-insensitive matching against variant names.
//!
//! ## Functions
//!
//! ### [`get_main_config_path`]
//! Returns the main configuration [`PathBuf`] by joining the user's home directory with `"deployment"`.
pub mod Database;
pub mod File;

use Common::Helper::Functions::getHomeDir;
use std::{ fmt, path::PathBuf, str::FromStr };

pub const RECURSIVE_VALUE: bool = true;
pub const NO_RECURSIVE_VALUE: bool = false;
pub const STEP_NEXT_RECURSIVE_VALUE: bool = true;
pub const NO_STEP_NEXT_RECURSIVE_VALUE: bool = false;

pub const PLUGIN_CONFIGFILE: &str = "config.json";
pub const PLUGIN_CONFIGUSERGROUPFILE: &str = "config_groupusers.json";

pub(crate) fn get_main_config_path() -> PathBuf {
    PathBuf::from(getHomeDir()).join("deployment")
}

macro_rules! impl_display_and_from_str {
    ($enum_name:ident { $($variant:ident),+ $(,)? }) => {
        impl fmt::Display for $enum_name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let value = match self {
                    $(Self::$variant => stringify!($variant),)+
                };
                f.write_str(value)
            }
        }

        impl FromStr for $enum_name {
            type Err = String;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                $(
                    if value.eq_ignore_ascii_case(stringify!($variant)) {
                        return Ok(Self::$variant);
                    }
                )+

                Err(format!("unsupported {} value: {}", stringify!($enum_name), value))
            }
        }
    };
}

#[repr(u32)]
#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum VerifiedTables {
    PATIENTS = 0x1,
}

impl Default for VerifiedTables {
    fn default() -> Self {
        Self::PATIENTS
    }
}

impl_display_and_from_str!(VerifiedTables { PATIENTS });

#[repr(u32)]
#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum QueryType {
    Unknown = 0x0,
    QueryUserById = 0x1,
    QueryUserByName = 0x2,
    QueryPatientRowResultData = 0x3,
    QueryPatientRowCountResultData = 0x4,
    QueryPatientResultData = 0x10,
    QueryPatientIdentifierResultData = 0x11,
    QueryPatientIdentifierListResultData = 0x12,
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
    QueryFormIdByParentFieldIdResultData = 0x113,
    QueryFieldIdByFieldNameResultData = 0x114,
    QueryFieldIdByFormFormValueResultData = 0x115,
    QueryFieldIdByChildFormIdResultData = 0x116,
    QueryProcessViewPivotTable = 0x117,
    QueryProcessViewPivotTableCount = 0x118,
    QueryProcessViewPivotColumns = 0x119,
    QueryFieldOptionsResultData = 0x120,
    QueryFormFieldOptionsResultData = 0x121,
    QueryChildFormValueResultData = 0x200,
    QueryEnumOptionResultData = 0x220,
    QueryTextValueResultData = 0x221,
    QueryNumberValueResultData = 0x222,
    QueryDatetimeValueResultData = 0x223,
    QueryBooleanValueResultData = 0x224,
    QueryInitialCreatedAtByFormValueIdResultData = 0x225,
    QueryInitialCreatedAtByProcessValueIdResultData = 0x226,
    QueryUniqueValuesOptionResultData = 0x330,
    QuerySnvLoadedResultData = 0x400,
}

impl Default for QueryType {
    fn default() -> Self {
        Self::Unknown
    }
}

impl_display_and_from_str!(QueryType {
    Unknown,
    QueryUserById,
    QueryUserByName,
    QueryPatientRowResultData,
    QueryPatientRowCountResultData,
    QueryPatientResultData,
    QueryPatientIdentifierResultData,
    QueryPatientIdentifierListResultData,
    QueryFormListByProcessIdResultData,
    QueryFormListByFormIdResultData,
    QueryFieldListResultData,
    QueryEnumOptionsResultData,
    QueryProcessValueIdResultData,
    QueryFormValueIdResultData,
    QueryProcessValueIdByPatientIdResultData,
    QueryProcessValueIdByPatientIdAndProcessIdResultData,
    QueryProcessFieldsByFormResultData,
    QueryProcessIdByProcessNameResultData,
    QueryProcessFormByIdResultData,
    QueryFormIdByFormNameResultData,
    QueryFormIdByFormValueIdResultData,
    QueryFormIdByParentFieldIdResultData,
    QueryFieldIdByFieldNameResultData,
    QueryFieldIdByFormFormValueResultData,
    QueryFieldIdByChildFormIdResultData,
    QueryProcessViewPivotTable,
    QueryProcessViewPivotTableCount,
    QueryProcessViewPivotColumns,
    QueryFieldOptionsResultData,
    QueryFormFieldOptionsResultData,
    QueryChildFormValueResultData,
    QueryEnumOptionResultData,
    QueryTextValueResultData,
    QueryNumberValueResultData,
    QueryDatetimeValueResultData,
    QueryBooleanValueResultData,
    QueryInitialCreatedAtByFormValueIdResultData,
    QueryInitialCreatedAtByProcessValueIdResultData,
    QueryUniqueValuesOptionResultData,
    QuerySnvLoadedResultData,
});

#[repr(u32)]
#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum WriteToDBType {
    Unknown = 0x0,
    InsertUser = 0x1,
    UpdateUser = 0x2,
    InsertPatient = 0x3,
    UpdatePatient = 0x4,
    InsertPatientIdentifier = 0x5,
    UpdatePatientIdentifier = 0x6,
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
    InsertFormField = 0x450,
    InsertProcessForms = 0x460,
    InsertFormFormFields = 0x470,
    UpdateFormFormFields = 0x480,
}

impl Default for WriteToDBType {
    fn default() -> Self {
        Self::Unknown
    }
}

impl_display_and_from_str!(WriteToDBType {
    Unknown,
    InsertUser,
    UpdateUser,
    InsertPatient,
    UpdatePatient,
    InsertPatientIdentifier,
    UpdatePatientIdentifier,
    InsertProcessValues,
    UpdateProcessValues,
    InsertFormValues,
    InsertFormValuesById,
    UpdateFormValues,
    InsertFormFormValues,
    UpdateFormFormValues,
    InsertOrUpdateEnumValue,
    InsertOrUpdateDatetimeValue,
    InsertOrUpdateTextValue,
    InsertOrUpdateNumberValue,
    InsertOrUpdateBooleanValue,
    InsertOrUpdateFormFieldOptions,
    DeactivateEnumValue,
    DeactivateDatetimeValue,
    DeactivateTextValue,
    DeactivateNumberValue,
    DeactivateBooleanValue,
    DeactivateFormFieldOptions,
    InsertProcess,
    InsertForm,
    InsertField,
    InsertEnumOption,
    InsertFieldOption,
    InsertFormField,
    InsertProcessForms,
    InsertFormFormFields,
    UpdateFormFormFields,
});

#[repr(u32)]
#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum KindOfDatabase {
    OnkoStar = 0x1,
    MolgenDB = 0x2,
}

impl Default for KindOfDatabase {
    fn default() -> Self {
        Self::MolgenDB
    }
}

impl_display_and_from_str!(KindOfDatabase { OnkoStar, MolgenDB });
