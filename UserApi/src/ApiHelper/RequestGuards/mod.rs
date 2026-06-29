/// # RequestGuards Module
///
/// This module provides HTTP request guard utilities for the API, including authentication,
/// authorization, and network response handling.
///
/// ## Features
///
/// - **Conditional Authentication**: Login-required features can be enabled via the `login_required` feature flag
/// - **OpenID/OAuth Integration**: Support for OpenID Connect endpoints (login, logout, auth, token URLs)
/// - **Secure HTTP Communication**: Integration with `SecureHttpFactory` for POST and GET requests
/// - **Generic Deserialization**: Type-safe JSON response parsing
///
/// ## Modules
///
/// - `ApiKey` - API key authentication (requires `login_required` feature)
/// - `AuthenticateToken` - Token-based authentication (requires `login_required` feature)
/// - `AuthenticateManager` - Authentication management (requires `login_required` feature)
/// - `NetworkResponse` - HTTP response handling
/// - `Redirector` - Request redirection logic
/// - `AuthHelper` - Authentication utilities (requires `login_required` feature)
///
/// ## Enums
///
/// ### `OIUrlType`
/// OpenID endpoint URL types for authentication flows.
///
/// ### `ApiUrlFunctionCaller`
/// API function caller identifiers for version management.
///
/// ## Functions
///
/// ### `post_oi_endpoint<T>`
/// Sends an asynchronous POST request to an OpenID endpoint with authentication.
///
/// **Parameters:**
/// - `path` - File path to configuration
/// - `url_encoded_data` - URL-encoded request payload
/// - `header` - HTTP header value
/// - `token` - Authentication token
/// - `auth` - Authorization credentials
/// - `endpoint` - Target endpoint URL
///
/// **Returns:** `Option<T>` - Deserialized response or `None` if request fails
///
/// ### `sync_post_oi_endpoint<T>`
/// Synchronous wrapper for `post_oi_endpoint`.
///
/// ### `get_oi_endpoint<T>`
/// Sends an asynchronous GET request to an OpenID endpoint with authentication.
///
/// **Parameters:**
/// - `path` - File path to configuration
/// - `header` - HTTP header value
/// - `token` - Authentication token
/// - `endpoint` - Target endpoint URL
///
/// **Returns:** `Option<T>` - Deserialized response or `None` if request fails
///
/// ### `sync_get_oi_endpoint<T>`
/// Synchronous wrapper for `get_oi_endpoint`.
use std::path::PathBuf;
use Common::Net::SecureHttp::SecureHttpFactory;
use serde::Deserialize;

#[cfg(feature = "login_required")]
pub(crate) mod ApiKey;
#[cfg(feature = "login_required")]
pub(crate) mod AuthenticateToken;
#[cfg(feature = "login_required")]
pub(crate) mod AuthenticateManager;
pub(crate) mod NetworkResponse;
pub(crate) mod Redirector;
#[cfg(feature = "login_required")]
pub(crate) mod AuthHelper;

pub(crate) mod Urls {
    custom_derive! {
        #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
        pub enum OIUrlType {
            #[default]
            LoginUrl = 0x1,
            LogoutUrl = 0x2,
            AuthUrl = 0x3,
            LDAPTokenUrl = 0x4,
            KCTokenUrl = 0x5,
            ConfigUrl = 0x6,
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

pub(crate) async fn post_oi_endpoint<T>(
    path: &PathBuf,
    url_encoded_data: Vec<String>,
    header: &str,
    token: &str,
    auth: &str,
    endpoint: &str
) -> Option<T>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let response = SecureHttpFactory::Post(
        path.as_os_str().to_str().unwrap(),
        endpoint,
        &url_encoded_data,
        false,
        token,
        header,
        "10",
        auth,
        "",
        true,
        true,
        None
    ).await?;

    if response.issuccessstatuscode {
        let res = serde_json::from_str::<T>(response.result.as_str());
        if let Ok(json) = res {
            return Some(json);
        }
    }

    None
}

#[allow(dead_code)]
pub(crate) fn sync_post_oi_endpoint<T>(
    path: &PathBuf,
    url_encoded_data: Vec<String>,
    header: &str,
    token: &str,
    auth: &str,
    endpoint: &str
) -> Option<T>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let responseResult = async_std::task::block_on(async {
        post_oi_endpoint::<T>(path, url_encoded_data, header, token, auth, endpoint).await
    });

    responseResult
}

pub(crate) async fn get_oi_endpoint<T>(
    path: &PathBuf,
    header: &str,
    token: &str,
    endpoint: &str
) -> Option<T>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let response = SecureHttpFactory::Get(
        path.as_os_str().to_str().unwrap(),
        endpoint,
        false,
        token,
        header,
        "",
        "",
        true,
        true,
        None
    ).await?;

    if response.issuccessstatuscode {
        let res = serde_json::from_str::<T>(response.result.as_str());
        if let Ok(json) = res {
            return Some(json);
        }
    }

    None
}

#[allow(dead_code)]
pub(crate) fn sync_get_oi_endpoint<T>(
    path: &PathBuf,
    header: &str,
    token: &str,
    endpoint: &str
) -> Option<T>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let responseResult = async_std::task::block_on(async {
        get_oi_endpoint::<T>(path, header, token, endpoint).await
    });

    responseResult
}
