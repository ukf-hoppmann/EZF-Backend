/// Module for handling request guards and authentication/authorization logic.
///
/// This module provides request guards for the API, including:
/// - **Redirector**: Handles request redirections
/// - **NetworkResponse**: Manages network response handling
/// - **Authentication** (when `login_required` feature is enabled):
///   - `AuthenticateToken`: Token validation guard
///   - `AuthenticateManager`: Manager authentication
///   - `OidcVerifier`: OpenID Connect token verification
///   - `AuthHelper`: Authentication helper utilities
///   - `AuthorizeToken`: Token authorization guard
///
/// # Features
///
/// Most authentication and authorization functionality is gated behind the `login_required` feature flag.
///
/// # Types
///
/// - `IdentitySource`: Enum representing identity provider sources (LDAP, Keycloak, Auto)
/// - `AuthorizeList`: Authorization list types (WhiteList, BlackLists)
/// - `UserGroup`: User group classifications with bitflags
/// - `AuthError`: Authentication error types
/// - `AuthScope`: Available authorization scopes (Read, Write, Delete)
/// - `Response`: Serializable response structure
/// - `Urls::OIUrlType`: OpenID endpoint URL types
/// - `Urls::ApiUrlFunctionCaller`: API URL function caller types
///
/// # Functions
///
/// - `post_oi_endpoint`: Async POST request to OpenID endpoint with deserialization
/// - `sync_post_oi_endpoint`: Synchronous wrapper for POST endpoint requests
/// - `get_oi_endpoint`: Async GET request to OpenID endpoint with deserialization
/// - `sync_get_oi_endpoint`: Synchronous wrapper for GET endpoint requests
/// - `log_oidc_endpoint_failure`: Logs OIDC endpoint call failures
///
/// All endpoint functions return `Option<T>` where T implements `Deserialize`, with `None` on failure.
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

use std::{ env, path::PathBuf };
use Common::Net::NonBlockingSecureHttp::SecureHttpFactory;
use Infrastructure::MainSetup::MainConfigFactory;
use serde::Deserialize;

#[cfg(feature = "login_required")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IdentitySource {
    LdapBoundary,
    Keycloak,
    Auto,
}

#[cfg(feature = "login_required")]
custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Clone, Copy, PartialEq, Eq)]
    pub enum AuthorizeList {
        WhiteList,
        ResourceTemplateBlackList,
        ResourceProcessRelatedBlackList,
    }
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
            UsrInfoUrl = 0x6,
            ConfigUrl = 0x7,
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

fn log_oidc_endpoint_failure(endpoint: &str, reason: &str) {
    Common::Logging::Logger::Log::Dump(
        "OIDC endpoint call failed for {}: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Warn,
        &[endpoint, reason]
    );
}

fn bool_from_env(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "y" | "on" => Some(true),
        "0" | "false" | "no" | "n" | "off" => Some(false),
        _ => None,
    }
}

fn oidc_allow_insecure_tls() -> bool {
    env::var("OIDC_ALLOW_INSECURE_TLS")
        .ok()
        .and_then(|value| bool_from_env(&value))
        .unwrap_or_else(|| MainConfigFactory::get_config().oiallowinsecuretls)
}

pub(crate) async fn post_oi_endpoint<T>(
    path: &PathBuf,
    url_encoded_data: &[String],
    header: &str,
    auth_header: &str,
    auth: &str,
    endpoint: &str
) -> Result<T, String>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let issecured = false;
    let timeout = "10";
    let phrase = "";
    let selfsignedcert = oidc_allow_insecure_tls();
    let proxy = None;

    let path = path.to_string_lossy().into_owned();
    let response = SecureHttpFactory::Post(
        &path,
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

    if !response.issuccessstatuscode {
        let error_string = format!("HTTP status {:?}", response.httpstatuscode);
        log_oidc_endpoint_failure(endpoint, &error_string);
        return Err(error_string);
    }

    match serde_json::from_str::<T>(response.result.as_str()) {
        Ok(json) => Ok(json),
        Err(error) => {
            log_oidc_endpoint_failure(endpoint, &format!("invalid JSON response: {error}"));
            Err(error.to_string())
        }
    }
}

#[allow(dead_code)]
pub(crate) fn sync_post_oi_endpoint<T>(
    path: &PathBuf,
    url_encoded_data: &[String],
    header: &str,
    auth_header: &str,
    auth: &str,
    endpoint: &str
) -> Result<T, String>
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
) -> Result<T, String>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let issecured = false;
    let auth = "";
    let phrase = "";
    let selfsignedcert = oidc_allow_insecure_tls();
    let proxy = None;

    let path = path.to_string_lossy().into_owned();
    let response = SecureHttpFactory::Get(
        &path,
        endpoint,
        issecured,
        auth_header,
        header,
        auth,
        phrase,
        selfsignedcert,
        proxy
    ).await?;

    if !response.issuccessstatuscode {
        let error_string = format!("HTTP status {:?}", response.httpstatuscode);
        log_oidc_endpoint_failure(endpoint, &error_string);
        return Err(error_string);
    }

    match serde_json::from_str::<T>(response.result.as_str()) {
        Ok(json) => Ok(json),
        Err(error) => {
            log_oidc_endpoint_failure(endpoint, &format!("invalid JSON response: {error}"));
            Err(error.to_string())
        }
    }
}

#[allow(dead_code)]
pub(crate) fn sync_get_oi_endpoint<T>(
    path: &PathBuf,
    header: &str,
    auth_header: &str,
    endpoint: &str
) -> Result<T, String>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let responseResult = async_std::task::block_on(async {
        get_oi_endpoint::<T>(path, header, auth_header, endpoint).await
    });

    responseResult
}
