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
