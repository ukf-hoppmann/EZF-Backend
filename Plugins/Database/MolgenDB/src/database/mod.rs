//! Internal MSSQL infrastructure owned by the MolgenDB plugin.
//!
//! The database plugin owns its concrete MSSQL infrastructure internally. This
//! module therefore owns the plugin-local MSSQL configuration and pooled connector lifecycle.
//! The neutral request/response contract remains in `DatabaseContracts` and is the only database
//! capability exposed through the plugin ABI.

mod config;
mod connector;
pub use config::Config;
pub(crate) use config::resolve_placeholder;
pub(crate) use connector::{ establish_connector, remove_connector };
