//! Application-level integration contracts for process dataset transfer.
//!
//! This crate belongs to the EZF application workspace. It is intentionally outside
//! Plugin-Platform and Plugin-SDK: the plugin SDK remains generic and knows nothing about
//! process datasets, concrete plugin names, or application API routes.
#![allow(non_snake_case)]

pub mod DatasetTransferContract;
