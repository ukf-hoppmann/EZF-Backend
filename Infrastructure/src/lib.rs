#![allow(non_snake_case)]

pub(crate) mod Logging;
pub mod Datasource;
pub mod DataTransfer;
pub mod MainSetup;
pub mod UserIdentity;
pub mod PatientManager;
pub(crate) mod Test;

#[cfg(target_os = "linux")]
pub(crate) const LOGGER_TARGET: &str = "unix";
#[cfg(target_os = "macos")]
pub(crate) const LOGGER_TARGET: &str = "macos";
#[cfg(target_os = "windows")]
pub(crate) const LOGGER_TARGET: &str = "windows";
