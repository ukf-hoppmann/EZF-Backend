/// Module for request guards and utility functions to handle API authentication,
/// authorization, and HTTP communication with external endpoints.
///
/// This module provides:
/// - **Authentication & Authorization**: Conditional modules for token validation,
///   manager authentication, and authorization checks (enabled via `login_required` feature)
/// - **User Groups**: Enum representing different user groups (MV, Onco, HumGen)
/// - **Error Handling**: `AuthError` enum for authentication-related errors
/// - **Authorization Scopes**: `AuthScope` enum defining access levels (Read, Write, Delete)
/// - **HTTP Utilities**: Functions for POST and GET requests to external OAuth/OIDC endpoints
///   with support for both async and synchronous operations
///
/// # Features
/// - `login_required`: Enables authentication, authorization, and related modules
///
/// # Enums
/// - `UserGroup`: Represents user group classifications
/// - `AuthError`: Authentication and authorization error types
/// - `AuthScope`: Access permission scopes
/// - `ResponseBody` & `Response`: Serializable response structures
/// - `OIUrlType`: OAuth/OIDC endpoint types
/// - `ApiUrlFunctionCaller`: API function caller types
///
/// # Functions
/// - `post_oi_endpoint`: Async POST request to external OAuth/OIDC endpoints
/// - `sync_post_oi_endpoint`: Synchronous wrapper for POST requests
/// - `get_oi_endpoint`: Async GET request to external OAuth/OIDC endpoints
/// - `sync_get_oi_endpoint`: Synchronous wrapper for GET requests
pub(crate) mod Redirector;
pub(crate) mod NetworkResponse;
#[cfg(feature = "login_required")]
pub(crate) mod AuthenticateToken;
#[cfg(feature = "login_required")]
pub(crate) mod AuthenticateManager;
#[cfg(feature = "login_required")]
pub(crate) mod OidcVerifier;
#[cfg(feature = "login_required")]
pub(crate) mod AuthHelper;
#[cfg(feature = "login_required")]
pub(crate) mod AuthorizeToken;

use std::path::PathBuf;
use Common::Net::NonBlockingSecureHttp::SecureHttpFactory;
use serde::Deserialize;

#[cfg(feature = "login_required")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IdentitySource {
    /// Existing behaviour: Keycloak authenticates the user and the backend calls the
    /// LDAP boundary endpoint to receive the application-specific identity token.
    LdapBoundary,

    /// New behaviour: Keycloak is used as the identity provider. The backend uses
    /// the Keycloak ID token / access token directly and does not call the LDAP
    /// boundary endpoint.
    Keycloak,

    /// Migration mode: first try the existing LDAP boundary. If it is not able to
    /// create an application token, fall back to direct Keycloak identity.
    Auto,
}

#[cfg(feature = "login_required")]
impl IdentitySource {
    #[cfg(feature = "login_required")]
    pub(crate) fn from_configuration(main_config: &Entities::Data::ConfigCore::MainConfig) -> Self {
        let value = main_config.oiidentitysource.trim();

        match value.trim().to_ascii_lowercase().as_str() {
            "keycloak" | "kc" => Self::Keycloak,
            "auto" | "hybrid" | "mixed" => Self::Auto,
            _ => Self::LdapBoundary,
        }
    }
}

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
