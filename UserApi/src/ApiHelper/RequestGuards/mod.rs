//! This module contains various request guards and helpers for API request handling.
//!
//! The following submodules are included, some of which are conditionally compiled with the `login_required` feature:
//! - `ApiKey`: Handles API key authentication (requires `login_required`).
//! - `JWToken`: Handles JWT token authentication (requires `login_required`).
//! - `JwTokenManager`: Manages JWT tokens (requires `login_required`).
//! - `NetworkResponse`: Provides utilities for network responses.
//! - `Redirector`: Handles HTTP redirects.
//! - `UserAuthorization`: Manages user authorization logic (requires `login_required`).
//! - `UserGroupAuthentication`: Handles user group authentication (requires `login_required`).
//!
//! The `Urls` submodule defines enums for various URL types and API function callers used within the application.
//!
//! # Enums
//! - `OIUrlType`: Represents different operational interface URL types, such as login and logout URLs.
//! - `ApiUrlFunctionCaller`: Represents different API function callers, such as version information.
//!
//! Both enums derive common traits for ease of use and are annotated for custom derive macros.
#[cfg(feature = "login_required")]
pub(crate) mod ApiKey;
#[cfg(feature = "login_required")]
pub(crate) mod JWToken;
#[cfg(feature = "login_required")]
pub(crate) mod JwTokenManager;
pub(crate) mod NetworkResponse;
pub(crate) mod Redirector;
#[cfg(feature = "login_required")]
pub(crate) mod UserAuthorization;
#[cfg(feature = "login_required")]
pub(crate) mod UserGroupAuthentication;

pub(crate) mod Urls {
    custom_derive! {
        #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
        pub enum OIUrlType {
            #[default]
            LoginUrl = 0x1,
            LogoutUrl = 0x2,
        }
    }

    custom_derive! {
        #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
        pub enum ApiUrlFunctionCaller {
            #[default]
            VERSION = 0x1,
         }
    }
}
