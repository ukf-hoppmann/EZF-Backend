/// Module for request guards and authentication/authorization helpers.
///
/// This module provides functionality for handling API authentication, authorization,
/// and HTTP requests to OpenID Connect (OI) endpoints. It includes support for:
///
/// - User group management (MV, Onco, HumGen)
/// - Authentication error handling
/// - Authorization scopes (Read, Write, Delete)
/// - HTTP responses with serialization support
/// - OpenID Connect URL types and API URL function callers
/// - Async and sync HTTP POST and GET operations to OI endpoints with secure connections
///
/// # Features
///
/// Most authentication and authorization components are gated behind the `login_required` feature flag.
///
/// # Examples
///
/// ```ignore
/// // Async POST request to OI endpoint
/// let result: Option<MyResponse> = post_oi_endpoint(
///     &path,
///     &url_encoded_data,
///     &header,
///     &auth_header,
///     &auth,
///     &endpoint
/// ).await;
///
/// // Sync wrapper for POST request
/// let result: Option<MyResponse> = sync_post_oi_endpoint(
///     &path,
///     &url_encoded_data,
///     &header,
///     &auth_header,
///     &auth,
///     &endpoint
/// );
///
/// // Async GET request to OI endpoint
/// let result: Option<MyResponse> = get_oi_endpoint(
///     &path,
///     &header,
///     &auth_header,
///     &endpoint
/// ).await;
/// ```
///
/// # Security
///
/// HTTP operations support self-signed certificates and can be configured with timeouts and silent modes.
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
#[cfg(feature = "login_required")]
pub(crate) mod AuthorizeToken;

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UserGroup {
        MV = 0x1, // Group Modellvorhaben
        Onco = 0x2,
        HumGen = 0x3,
    }
}

#[cfg(feature = "login_required")]
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AuthError {
    MissingToken,
    InvalidToken,
    TokenExpired,
    Forbidden,
    KeycloakError,
    OtherError(String),
}

#[allow(unused)]
#[cfg(feature = "login_required")]
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AuthScope {
    Read,
    Write,
    Delete,
}

#[cfg(feature = "login_required")]
#[derive(serde::Serialize)]
pub enum ResponseBody {
    Message(String),
}

#[cfg(feature = "login_required")]
#[derive(serde::Serialize)]
#[serde(crate = "rocket::serde")]
pub struct Response {
    pub body: ResponseBody,
}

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
    url_encoded_data: &Vec<String>,
    header: &str,
    auth_header: &str,
    auth: &str,
    endpoint: &str
) -> Option<T>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let issecured = false;
    let timeout = "10";
    let phrase = "";
    let silent = true;
    let selfsignedcert = true;
    let proxy = None;

    let response = SecureHttpFactory::Post(
        path.as_os_str().to_str().unwrap(),
        endpoint,
        url_encoded_data,
        issecured,
        auth_header,
        header,
        timeout,
        auth,
        phrase,
        silent,
        selfsignedcert,
        proxy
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
    url_encoded_data: &Vec<String>,
    header: &str,
    auth_header: &str,
    auth: &str,
    endpoint: &str
) -> Option<T>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let responseResult = async_std::task::block_on(async {
        post_oi_endpoint::<T>(path, url_encoded_data, header, auth_header, auth, endpoint).await
    });

    responseResult
}

pub(crate) async fn get_oi_endpoint<T>(
    path: &PathBuf,
    header: &str,
    auth_header: &str,
    endpoint: &str
) -> Option<T>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let issecured = false;
    let auth = "";
    let phrase = "";
    let silent = true;
    let selfsignedcert = true;
    let proxy = None;

    let response = SecureHttpFactory::Get(
        path.as_os_str().to_str().unwrap(),
        endpoint,
        issecured,
        auth_header,
        header,
        auth,
        phrase,
        silent,
        selfsignedcert,
        proxy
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
    auth_header: &str,
    endpoint: &str
) -> Option<T>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let responseResult = async_std::task::block_on(async {
        get_oi_endpoint::<T>(path, header, auth_header, endpoint).await
    });

    responseResult
}
