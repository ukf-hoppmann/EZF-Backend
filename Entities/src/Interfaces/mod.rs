//! Defines shared interface modules and strongly typed enums used to classify
//! data, repositories, user-facing operations, and data access strategies
//! across the application.

/// Declares the core data interface abstractions.

/// Declares repository interface abstractions for working with application data.

/// Identifies the logical type of data handled by the system.
///
/// This enum is used to distinguish between core entities, process-related
/// structures, persisted results, and error data. It is serializable,
/// hashable, and copyable so it can be safely used in configuration,
/// persistence, and lookup scenarios.

/// Implements `Display` and `FromStr` for enums by mapping variant names
/// directly to their string representations.
///
/// The generated `Display` implementation returns the exact variant name,
/// while `FromStr` performs a case-insensitive match against variant names.
/// Unknown input results in `Err(())`.

/// Identifies the repository category responsible for a specific data source
/// or persistence concern.
///
/// This enum is commonly used to route requests to the correct repository
/// implementation, such as core data, configuration, results, persistence,
/// or error handling repositories.

/// Identifies a supported user-facing function or operation within the system.
///
/// Variants represent higher-level application actions such as fetching
/// configuration, retrieving patient-related data, listing processes or forms,
/// importing/exporting datasets, and persisting data for analysis workflows.

/// Identifies the underlying access mechanism used to read or write data.
///
/// This enum distinguishes between file-based and database-backed access
/// patterns and can be used to select the appropriate data provider at runtime.
pub mod IData;
pub mod IDataRepository;

use serde::{ Deserialize, Serialize };
use std::{ fmt, str::FromStr };

#[derive(Debug, Default, Serialize, Deserialize, Copy, Clone, Hash, Eq, PartialEq)]
pub enum KindOfDataType {
    #[default]
    Unknown = 0x0,
    PatientCore = 0x1,
    ConfigCore = 0x2,
    Process = 0x10,
    Form = 0x11,
    Fieldextension = 0x12,
    ViewByProcess = 0x13,
    ResultData = 0x20,
    PersistData = 0x21,
    Error = 0x100,
}

macro_rules! impl_display_from_str {
    ($ty:ty { $($variant:ident),+ $(,)? }) => {
        impl fmt::Display for $ty {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let value = match self {
                    $(Self::$variant => stringify!($variant),)+
                };
                f.write_str(value)
            }
        }

        impl FromStr for $ty {
            type Err = ();

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                $(if value.eq_ignore_ascii_case(stringify!($variant)) {
                    return Ok(Self::$variant);
                })+

                Err(())
            }
        }
    };
}

#[derive(Debug, Default, Serialize, Deserialize, Copy, Clone, Hash, Eq, PartialEq)]
pub enum KindOfRepoType {
    #[default]
    Unknown = 0x0,
    COREDATAREPO = 0x1,
    CONFIGREPO = 0x2,
    PANELREPO = 0x3,
    ERRORREPO = 0x4,
    RESULTREPO = 0x5,
    PERSISTREPO = 0x6,
    TESTREPO = 0x100,
}

impl_display_from_str!(KindOfRepoType {
    Unknown,
    COREDATAREPO,
    CONFIGREPO,
    PANELREPO,
    ERRORREPO,
    RESULTREPO,
    PERSISTREPO,
    TESTREPO,
});

#[derive(Debug, Default, Serialize, Deserialize, Copy, Clone, Hash, Eq, PartialEq)]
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
    DATASETEXPORTER = 0x20,
    DATASETIMPORTER = 0x30,
    PROCSSTEMPLATEIMPORTER = 0x31,
    PERSISTALLPATIENTSFORANALYSIS = 0x200,
    SNVLOAD = 0x201,
    SNVCACHE = 0x202,
}

impl_display_from_str!(KindOfUserFunction {
    Unknown,
    CONFIGURATION,
    SINGLEUSER,
    SINGLEPATIENT,
    PATIENTLIST,
    TABLEROWCOUNT,
    PROCESSLISTTEMPLATES,
    PROCESSLISTBYPATIENTID,
    FORMLISTBYPROCESSID,
    FORMFIELDSBYFORMID,
    RECURSIVEFORMFIELDSBYFORMID,
    FORMBYPATIENTID,
    RECURSIVEFORMBYPATIENTID,
    VIEWBYPROCESSIDROWCOUNT,
    VIEWBYPROCESSID,
    FIELDEXTENSION,
    DATASETEXPORTER,
    DATASETIMPORTER,
    PROCSSTEMPLATEIMPORTER,
    PERSISTALLPATIENTSFORANALYSIS,
    SNVLOAD,
    SNVCACHE,
});

#[derive(Debug, Default, Serialize, Deserialize, Copy, Clone, Hash, Eq, PartialEq)]
pub enum KindOfDataAccessType {
    #[default]
    Unknown = 0x0,
    FILES = 0x1,
    DATABASE = 0x2,
}

impl_display_from_str!(KindOfDataAccessType {
    Unknown,
    FILES,
    DATABASE,
});
