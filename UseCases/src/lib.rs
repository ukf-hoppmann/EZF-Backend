#![allow(non_snake_case)]

/// Application-layer functionality of the EZF Backend.
///
/// The crate contains application services and contracts that are shared across the runtime,
/// including user identity and dataset transfer. Patient master-data behavior is owned by the
/// dynamically loaded `PatientMaster` domain plugin, not by this crate. Plugin loading and plugin
/// contracts live in the independent `PluginHost` and `PluginContracts` crates.
///
/// # Modules
///
/// - `UserIdentity`: user persistence use case and domain model
/// - `DataTransfer`: dataset import/export application service and port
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

pub mod DataTransfer;
pub mod UserIdentity;
