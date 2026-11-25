#![allow(non_snake_case)]

pub mod Datasource;
pub mod DataTransfer;
pub mod MainSetup;
pub mod UserIdentity;
pub(crate) mod Test;
pub(crate) mod Logging;

#[cfg(target_os = "linux")]
pub(crate) const LOGGER_TARGET: &str = "unix";
#[cfg(target_os = "macos")]
pub(crate) const LOGGER_TARGET: &str = "macos";
#[cfg(target_os = "windows")]
pub(crate) const LOGGER_TARGET: &str = "windows";
