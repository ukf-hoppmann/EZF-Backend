/// Module containing request guards and helper utilities for API request handling.
///
/// This module provides authentication and authorization mechanisms for the API, including:
/// - JWT token validation and management (when `login_required` feature is enabled)
/// - User authorization checks (when `login_required` feature is enabled)
/// - User group authentication (when `login_required` feature is enabled)
/// - Network response handling
/// - Request redirection utilities
///
/// # Features
/// - `login_required`: Enables JWT-based authentication, authorization, and group authentication guards
///
/// # Submodules
/// - `JWToken`: JWT token parsing and validation
/// - `JwTokenManager`: JWT token lifecycle management
/// - `NetworkResponse`: Standardized network response formatting
/// - `Redirector`: Request redirection utilities
/// - `UserAuthorization`: User-level authorization checks
/// - `UserGroupAuthentication`: Group-based authentication validation
/// - `Urls`: Enumeration definitions for OAuth/OpenID URLs and API function callers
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
