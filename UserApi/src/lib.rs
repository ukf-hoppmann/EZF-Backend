//! # UserApi Library
//!
//! This crate provides the core functionality for the UserApi backend.
//!
//! ## Modules
//! - [`ApiHelper`]: Contains helper utilities for API operations.
//! - [`RestApi`]: Implements the REST API endpoints and related logic.
//! - [`Tests`]: Internal module containing tests for the library.
//!
//! ## Crate Attributes
//! - `#![allow(non_snake_case)]`: Allows non-snake-case naming conventions throughout the crate.
//!
//! ## External Crates
//! - `custom_derive`: Provides custom derive macros.
//! - `enum_derive`: Provides macros for deriving enums.
//!
//! ## Usage
//! Import the necessary modules as needed to build and extend the UserApi backend functionality.
#![allow(non_snake_case)]

pub mod ApiHelper;
pub mod RestApi;
pub(crate) mod Tests;

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;
