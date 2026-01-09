//! This module contains various request guards and helpers for API handling.
//!
//! The following submodules are conditionally compiled with the `no_ux_testing` feature:
//! - `ApiKey`: Handles API key authentication.
//! - `JWToken`: Handles JWT token authentication.
//! - `JwTokenManager`: Manages JWT tokens.
//! - `UserAuthorization`: Handles user authorization logic.
//! - `UserGroupAuthentication`: Handles user group authentication.
//!
//! The following submodules are always included:
//! - `NetworkResponse`: Handles network responses.
//! - `Redirector`: Handles request redirection.
//!
//! The `Urls` submodule defines enums for URL types and API function callers:
//! - `OIUrlType`: Represents different operational interface URLs (e.g., login, logout).
//! - `ApiUrlFunctionCaller`: Represents API function callers (e.g., version endpoint).
#[cfg(feature = "no_ux_testing")]
pub(crate) mod ApiKey;
#[cfg(feature = "no_ux_testing")]
pub(crate) mod JWToken;
#[cfg(feature = "no_ux_testing")]
pub(crate) mod JwTokenManager;
pub(crate) mod NetworkResponse;
pub(crate) mod Redirector;
#[cfg(feature = "no_ux_testing")]
pub(crate) mod UserAuthorization;
#[cfg(feature = "no_ux_testing")]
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
