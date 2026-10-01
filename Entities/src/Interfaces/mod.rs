//! Defines shared data interfaces and strongly typed enums used across the application.

/// Declares the core data interface abstractions.

/// Identifies the logical type of data handled by the system.
///
/// This enum is used to distinguish between core entities, process-related
/// structures, persisted results, and error data. It is serializable,
/// hashable, and copyable so it can be safely used in configuration,
/// persistence, and lookup scenarios.

pub mod IData;
pub mod IDynamic;

use serde::{ Deserialize, Serialize };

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
