//! # Datasource Module
//!
//! This module provides shared datasource identifiers and configuration constants
//! used by infrastructure components.
//!
//! ## Constants
//!
//! - [`RECURSIVE_VALUE`] - Indicates recursive behavior is enabled
//! - [`NO_RECURSIVE_VALUE`] - Indicates recursive behavior is disabled
//! - [`STEP_NEXT_RECURSIVE_VALUE`] - Indicates stepping to the next recursive level is enabled
//! - [`NO_STEP_NEXT_RECURSIVE_VALUE`] - Indicates stepping to the next recursive level is disabled
//! - [`PLUGIN_CONFIGFILE`] - Default filename for plugin configuration (`config.json`)
//! - [`PLUGIN_CONFIGUSERGROUPFILE`] - Default filename for plugin user group configuration (`config_groupusers.json`)
//! - [`DatabaseExecutor`] - Central runtime boundary for invoking the configured database plugin
//!
//! ## Enumerations

//!
//! ### [`VerifiedTables`]
//! Represents the set of verified database tables available for operations.
//!

use std::{fmt, str::FromStr};

pub const RECURSIVE_VALUE: bool = true;
pub const NO_RECURSIVE_VALUE: bool = false;
pub const STEP_NEXT_RECURSIVE_VALUE: bool = true;
pub const NO_STEP_NEXT_RECURSIVE_VALUE: bool = false;

pub const PLUGIN_CONFIGFILE: &str = "config.json";
pub const PLUGIN_CONFIGUSERGROUPFILE: &str = "config_groupusers.json";

pub mod DatabaseExecutor;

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
