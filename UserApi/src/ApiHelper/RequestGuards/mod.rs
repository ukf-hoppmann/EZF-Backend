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
/// - `AuthorizeList`: Static resource whitelist types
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
/// - `get_oi_endpoint`: Async GET request to OpenID endpoint with deserialization
/// - `post_uma_decision_endpoint`: Handles Keycloak UMA decision responses, including the
///   documented `403 access_denied` permission-denial outcome
/// - `log_oidc_endpoint_failure`: Logs classified OIDC endpoint failures
pub(crate) mod Redirector;
pub(crate) mod NetworkResponse;
pub(crate) mod AuthenticateToken;
pub(crate) mod AuthenticateManager;
pub(crate) mod OidcVerifier;
pub(crate) mod AuthHelper;
pub(crate) mod AuthorizeToken;
pub(crate) mod CookiePolicy;

pub(crate) const SID_TOKEN: &str = "sid_token";

/// Maximum lifetime for a synthetic Selenium/component-test session.
#[cfg(all(feature = "component-test-auth", debug_assertions))]
pub(crate) const COMPONENT_TEST_SESSION_TTL_SECONDS: i64 = 1800;

use std::{ env, path::PathBuf };
use crate::ApiHelper::Http::{ SecureHttpFactory, SecureHttpResponse };
use ApplicationConfig::MainConfig;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IdentitySource {
    LdapBoundary,
    Keycloak,
    Auto,
}

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Clone, Copy, PartialEq, Eq)]
    pub enum AuthorizeList {
        WhiteList,
    }
}

impl IdentitySource {
    pub(crate) fn from_configuration(main_config: &ApplicationConfig::MainConfig) -> Self {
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

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AuthError {
    MissingToken,
    InvalidToken,
    TokenExpired,
    Forbidden,
    KeycloakError,
    /// Refresh did not produce a usable replacement token; callers may revalidate the current
    /// access token before rejecting a proactive refresh.
    RefreshAttemptFailed(String),
    PluginDispatcherOverloaded(String),
    OtherError(String),
}

#[allow(unused)]
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum AuthScope {
    Read,
    Write,
    Delete,
}

#[derive(serde::Serialize)]
pub enum ResponseBody {
    Message(String),
}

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

fn bool_from_env(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "y" | "on" => Some(true),
        "0" | "false" | "no" | "n" | "off" => Some(false),
        _ => None,
    }
}

fn oidc_allow_insecure_tls(config: &MainConfig) -> bool {
    env::var("OIDC_ALLOW_INSECURE_TLS")
        .ok()
        .and_then(|value| bool_from_env(&value))
        .unwrap_or(config.oiallowinsecuretls)
}

fn log_oidc_endpoint_failure(
    operation: &str,
    endpoint: &str,
    reason: &str,
    is_server_error: bool,
    request_id: uuid::Uuid
) {
    if is_server_error {
        log::error!(
            target: crate::LOGGER_TARGET,
            "OIDC_{} outcome=failed request_id={} endpoint={} reason={}",
            operation,
            request_id,
            endpoint,
            reason
        );
    } else {
        log::warn!(
            target: crate::LOGGER_TARGET,
            "OIDC_{} outcome=failed request_id={} endpoint={} reason={}",
            operation,
            request_id,
            endpoint,
            reason
        );
    }
}

fn oidc_error_code(response_body: &str) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(response_body).ok()?;
    value
        .get("error")
        .and_then(serde_json::Value::as_str)
        .filter(|code| {
            !code.is_empty() && code.chars().all(|character|
                character.is_ascii_alphanumeric() || character == '_' || character == '-'
            )
        })
        .map(str::to_owned)
}

fn is_expected_uma_denial(status: http::StatusCode, response_body: &str) -> bool {
    status == http::StatusCode::FORBIDDEN &&
        oidc_error_code(response_body).as_deref() == Some("access_denied")
}

async fn post_oidc_response(
    config: &MainConfig,
    path: &PathBuf,
    url_encoded_data: &[String],
    header: &str,
    auth_header: &str,
    auth: &str,
    endpoint: &str,
    operation: &str,
    request_id: uuid::Uuid
) -> Result<SecureHttpResponse, String> {
    let issecured = false;
    let timeout = "10";
    let phrase = "";
    let selfsignedcert = oidc_allow_insecure_tls(config);
    let path = path.to_string_lossy().into_owned();

    SecureHttpFactory::Post(
        &path,
        endpoint,
        url_encoded_data,
        issecured,
        auth_header,
        header,
        timeout,
        auth,
        phrase,
        selfsignedcert
    ).await.map_err(|error| {
        log_oidc_endpoint_failure(
            operation,
            endpoint,
            &format!("request failed: {error}"),
            false,
            request_id
        );
        error
    })
}

fn deserialize_oidc_response<T>(
    response: SecureHttpResponse,
    endpoint: &str,
    operation: &str,
    request_id: uuid::Uuid
) -> Result<T, String>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    if !response.issuccessstatuscode {
        let error_code = oidc_error_code(&response.result);
        let error_string = match error_code {
            Some(code) => format!("HTTP status {} (OAuth error {})", response.httpstatuscode, code),
            None => format!("HTTP status {}", response.httpstatuscode),
        };
        log_oidc_endpoint_failure(
            operation,
            endpoint,
            &error_string,
            response.httpstatuscode.is_server_error(),
            request_id
        );
        return Err(error_string);
    }

    serde_json::from_str::<T>(response.result.as_str()).map_err(|error| {
        log_oidc_endpoint_failure(
            operation,
            endpoint,
            &format!("invalid JSON response: {error}"),
            true,
            request_id
        );
        error.to_string()
    })
}

/// Performs a regular OIDC POST call. The operation label distinguishes token exchange,
/// token refresh, and other grants in diagnostics without logging credentials or token values.
pub(crate) async fn post_oi_endpoint<T>(
    config: &MainConfig,
    path: &PathBuf,
    url_encoded_data: &[String],
    header: &str,
    auth_header: &str,
    auth: &str,
    endpoint: &str,
    operation: &str,
    request_id: uuid::Uuid
) -> Result<T, String>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let response = post_oidc_response(
        config,
        path,
        url_encoded_data,
        header,
        auth_header,
        auth,
        endpoint,
        operation,
        request_id
    ).await?;

    deserialize_oidc_response(response, endpoint, operation, request_id)
}

/// Performs a Keycloak UMA decision request.
///
/// With `response_mode=decision`, Keycloak's HTTP 403 response with OAuth error
/// `access_denied` is the expected negative permission decision. It is returned as `Ok(None)` and
/// is deliberately not logged as an OIDC endpoint failure. Other HTTP
/// errors, transport failures, and malformed successful responses remain technical errors.
pub(crate) async fn post_uma_decision_endpoint<T>(
    config: &MainConfig,
    path: &PathBuf,
    url_encoded_data: &[String],
    header: &str,
    auth_header: &str,
    auth: &str,
    endpoint: &str,
    request_id: uuid::Uuid
) -> Result<Option<T>, String>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let response = post_oidc_response(
        config,
        path,
        url_encoded_data,
        header,
        auth_header,
        auth,
        endpoint,
        "UMA_DECISION",
        request_id
    ).await?;

    if is_expected_uma_denial(response.httpstatuscode, &response.result) {
        return Ok(None);
    }

    deserialize_oidc_response(response, endpoint, "UMA_DECISION", request_id).map(Some)
}

pub(crate) async fn get_oi_endpoint<T>(
    config: &MainConfig,
    path: &PathBuf,
    header: &str,
    auth_header: &str,
    endpoint: &str,
    operation: &str,
    request_id: uuid::Uuid
) -> Result<T, String>
    where T: for<'a> Deserialize<'a> + std::fmt::Debug
{
    let issecured = false;
    let auth = "";
    let phrase = "";
    let selfsignedcert = oidc_allow_insecure_tls(config);
    let path = path.to_string_lossy().into_owned();
    let response = SecureHttpFactory::Get(
        &path,
        endpoint,
        issecured,
        auth_header,
        header,
        auth,
        phrase,
        selfsignedcert
    ).await.map_err(|error| {
        log_oidc_endpoint_failure(
            operation,
            endpoint,
            &format!("request failed: {error}"),
            false,
            request_id
        );
        error
    })?;

    deserialize_oidc_response(response, endpoint, operation, request_id)
}


#[cfg(test)]
mod oidc_response_tests {
    use super::is_expected_uma_denial;
    use http::StatusCode;

    #[test]
    fn recognizes_keycloak_uma_access_denied_response() {
        assert!(is_expected_uma_denial(
            StatusCode::FORBIDDEN,
            r#"{"error":"access_denied","error_description":"request_denied"}"#
        ));
    }

    #[test]
    fn does_not_treat_unrelated_forbidden_response_as_permission_denial() {
        assert!(!is_expected_uma_denial(
            StatusCode::FORBIDDEN,
            r#"{"error":"invalid_client"}"#
        ));
        assert!(!is_expected_uma_denial(StatusCode::FORBIDDEN, "Forbidden"));
    }

    #[test]
    fn does_not_treat_server_error_as_permission_denial() {
        assert!(!is_expected_uma_denial(
            StatusCode::INTERNAL_SERVER_ERROR,
            r#"{"error":"access_denied"}"#
        ));
    }
}
