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

pub const RECURSIVE_VALUE: bool = true;
pub const NO_RECURSIVE_VALUE: bool = false;
pub const STEP_NEXT_RECURSIVE_VALUE: bool = true;
pub const NO_STEP_NEXT_RECURSIVE_VALUE: bool = false;

pub const PLUGIN_CONFIGFILE: &str = "config.json";
pub const PLUGIN_CONFIGUSERGROUPFILE: &str = "config_groupusers.json";

pub mod DatabaseExecutor;
