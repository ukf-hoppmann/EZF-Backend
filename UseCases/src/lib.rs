#![allow(non_snake_case)]

/// Application-layer functionality of the EZF Backend.
///
/// The crate contains the current patient-management application ports and the
/// plugin lifecycle/API-contract infrastructure. Legacy Protocol/Request/
/// Operation compatibility modules have been removed.
///
/// # Modules
///
/// - `PatientManager`: Application ports and patient-related use cases
/// - `Plugin`: Plugin loading, lifecycle management, and API contracts
///
/// # Main Functions
///
/// - `GetPluginDatabaseConfigPath()`: Resolves the database configuration path for a plugin
///
/// # Thread Safety
///
/// Current application services provide their own synchronization where required.
///
/// # Errors
///
/// Operations may fail due to configuration, plugin lifecycle, permission, or
/// application-specific errors.

pub mod PatientManager;
pub mod Plugin;

use std::path::PathBuf;
use Common::Helper::Functions::getPluginRootDir;

pub fn GetPluginDatabaseConfigPath(name: &str) -> PathBuf {
    let mut path = PathBuf::from(getPluginRootDir());
    path.push("database");
    path.push(name);
    path
}

/// Re-export of the stable plugin ABI crate for the exported plugin constructor macro.
pub use PluginAbi;
