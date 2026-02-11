//! This module provides various submodules for handling database transformations.
//!
//! - `Analysis`: Available when the `analyse_db` feature is enabled, provides analysis-related functionality.
//! - `DBLoader`: Contains logic for loading data into the database.
//! - `Entities`: Defines database entity structures and related operations.
//! - `FormUpdater`: Handles updates to form-related data in the database.
//! - `PatientUpdater`: Manages updates to patient information in the database.
//! - `UserUpdater`: Responsible for updating user data in the database.
#[cfg(feature = "analysis_db")]
pub(crate) mod Analysis;
pub(crate) mod DBImport;
pub(crate) mod Entities;
pub(crate) mod FormUpdater;
pub(crate) mod PatientUpdater;
pub(crate) mod UserUpdater;
