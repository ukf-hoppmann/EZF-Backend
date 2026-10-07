#![allow(non_snake_case)]

/// Application-layer functionality of the EZF Backend.
///
/// The crate contains the current patient-management application ports and
/// application services. Plugin loading and plugin contracts live in the
/// independent `PluginHost` and `PluginContracts` crates.
///
/// # Modules
///
/// - `PatientManager`: Application ports and patient-related use cases
/// - `DataTransfer`: Dataset import/export application service and port
///
/// # Main Functions
/// # Thread Safety
///
/// Current application services provide their own synchronization where required.
///
/// # Errors
///
/// Operations may fail due to application-specific configuration, permission,
/// or persistence errors.

pub mod PatientManager;
pub mod DataTransfer;
pub mod UserIdentity;
