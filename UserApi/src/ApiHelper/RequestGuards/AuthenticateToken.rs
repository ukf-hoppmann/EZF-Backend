//! JWT/session authentication guard backed by the API `AppState`.
//!
//! All request-time configuration and mutable session state is obtained from `AppState`; the
//! request guard does not read process-wide configuration or global authentication singletons.

use crate::ApiHelper::{
    AppState::AppState,
    RequestGuards::{
        AuthError,
        AuthenticateManager::{ AuthService, normalize_group_name },
        Response,
        ResponseBody,
    },
};
use crate::ApiHelper::RequestGuards::SID_TOKEN;
use crate::ApiHelper::ApiFairings::RequestCorrelation;
use jsonwebtoken::{ errors::ErrorKind, TokenData };
use rocket::{ http::Status, request::{ FromRequest, Outcome }, Request };
use rocket_okapi::request::{ OpenApiFromRequest, RequestHeaderInput };
use serde_json::Value;
use std::{ collections::HashMap, path::PathBuf };

#[derive(Debug, Clone)]
pub struct AuthenticateToken {
    pub user_id: String,
    pub session_key: String,
    pub username: String,
    pub given_name: String,
    pub family_name: String,
    pub ldap_token: String,
    pub groups: Vec<String>,
    /// True only for a server-issued, short-lived Selenium/component-test session.
    /// This marker is derived from server-side session state and is never client controlled.
    pub(crate) component_test_session: bool,
}

impl<'r> OpenApiFromRequest<'r> for &'r AuthenticateToken {
    fn from_request_input(
        _gen: &mut rocket_okapi::r#gen::OpenApiGenerator,
        _name: String,
        _required: bool
    ) -> rocket_okapi::Result<RequestHeaderInput> {
        Ok(RequestHeaderInput::None)
    }
}

/// True only for the deliberately narrow, debug-build capacity-test path.
///
/// Activation requires all of:
/// - the `backend-capacity-test` Cargo feature,
/// - a debug build (`debug_assertions`),
/// - `EZF_BACKEND_CAPACITY_TEST=1`,
/// - a loopback TCP peer, and
/// - GET /getPatientList (taking the configured API base path into account).
///
/// This deliberately does not create a generic header/cookie-based auth bypass.
#[cfg(all(feature = "backend-capacity-test", debug_assertions))]
fn capacity_test_resource_path<'a>(path: &'a str, base_url_extension: Option<&str>) -> &'a str {
    let raw_path = path.trim_end_matches('/');
    let base = base_url_extension.unwrap_or("/").trim().trim_end_matches('/');

    if base.is_empty() || base == "/" {
        return raw_path;
    }

    raw_path
        .strip_prefix(base)
        .filter(|resource| resource.starts_with('/'))
        .unwrap_or(raw_path)
}

pub(crate) fn is_backend_capacity_test_request(request: &Request<'_>) -> bool {
    #[cfg(all(feature = "backend-capacity-test", debug_assertions))]
    {
        use rocket::http::Method;
        use std::sync::{ atomic::{ AtomicBool, Ordering }, OnceLock };

        static CAPACITY_MODE_ENABLED: OnceLock<bool> = OnceLock::new();
        if
            !*CAPACITY_MODE_ENABLED.get_or_init(|| {
                std::env::var("EZF_BACKEND_CAPACITY_TEST").ok().as_deref() == Some("1")
            })
        {
            return false;
        }
        let loopback_peer = request.remote().is_some_and(|peer| peer.ip().is_loopback());
        let loopback_host = request.host().is_some_and(|host| {
            let domain = host.domain();
            domain.as_str().eq_ignore_ascii_case("localhost") ||
                domain == "127.0.0.1" ||
                domain == "::1"
        });
        if request.method() != Method::Get || !loopback_peer || !loopback_host {
            return false;
        }

        let base_url_extension = request
            .rocket()
            .state::<AppState>()
            .and_then(|state| state.config().baseUrlExtension.as_deref());
        let resource_path = capacity_test_resource_path(
            request.uri().path().as_str(),
            base_url_extension
        );
        if resource_path != "/getPatientList" {
            return false;
        }

        static ACTIVATION_LOGGED: AtomicBool = AtomicBool::new(false);
        if !ACTIVATION_LOGGED.swap(true, Ordering::Relaxed) {
            log::warn!(
                target: crate::LOGGER_TARGET,
                "BACKEND-CAPACITY TEST MODE ENABLED request_id={}: synthetic principal is allowed only for loopback GET /getPatientList; external auth and Keycloak permission checks are bypassed for this route.",
                RequestCorrelation::request_id(request)
            );
        }
        true
    }
    #[cfg(not(all(feature = "backend-capacity-test", debug_assertions)))]
    {
        let _ = request;
        false
    }
}

#[cfg(all(feature = "backend-capacity-test", debug_assertions))]
fn backend_capacity_test_token() -> AuthenticateToken {
    AuthenticateToken {
        user_id: "backend-capacity,backend-capacity".to_owned(),
        session_key: crate::ApiHelper::SessionContext::opaque_session_id("backend-capacity-test"),
        username: "backend-capacity".to_owned(),
        given_name: "Backend".to_owned(),
        family_name: "Capacity Test".to_owned(),
        ldap_token: String::new(),
        groups: vec!["MV/CapacityTest".to_owned()],
        component_test_session: false,
    }
}

#[cfg(all(feature = "component-test-auth", debug_assertions))]
fn normalize_groups(groups: Vec<String>) -> Vec<String> {
    groups
        .into_iter()
        .map(|group| normalize_group_name(&group))
        .collect()
}

fn map_jwt_error(error: ErrorKind) -> AuthError {
    match error {
        ErrorKind::ExpiredSignature => AuthError::TokenExpired,
        | ErrorKind::InvalidToken
        | ErrorKind::InvalidKeyFormat
        | ErrorKind::InvalidSignature
        | ErrorKind::InvalidIssuer
        | ErrorKind::InvalidAudience
        | ErrorKind::InvalidAlgorithm => AuthError::InvalidToken,
        other => AuthError::OtherError(format!("JWT validation failed: {other:?}")),
    }
}

fn build_authenticate_token(
    auth: &AuthService,
    jwt: TokenData<HashMap<String, Value>>,
    token: String,
    groups: Vec<String>,
    session_token: &str,
    userkeys: &str,
    request_id: uuid::Uuid
) -> AuthenticateToken {
    let user_id = auth.get_user_identifier(&jwt, userkeys);
    let username = user_id
        .split_once(',')
        .map(|(username, _)| username.to_owned())
        .unwrap_or_else(|| user_id.clone());
    let (given_name, family_name) = auth.create_user_first_last_name(&jwt, userkeys);

    log::debug!(
        target: crate::LOGGER_TARGET,
        "AUTHENTICATION_VALIDATED request_id={} user={}",
        request_id,
        username
    );

    AuthenticateToken {
        user_id,
        session_key: crate::ApiHelper::SessionContext::opaque_session_id(session_token),
        username,
        given_name,
        family_name,
        ldap_token: token,
        groups,
        component_test_session: false,
    }
}

async fn validate_session(
    state: &AppState,
    path: &PathBuf,
    session_token: &str,
    request_id: uuid::Uuid
) -> Result<(TokenData<HashMap<String, Value>>, String, Vec<String>), AuthError> {
    let auth = state.auth();
    let config = state.config();

    let (audience, identity_token, identity_source) = auth
        .identity_token(session_token)
        .ok_or(AuthError::TokenExpired)?;

    let identity_data = match
        auth.validate_identity_token(&identity_token, &audience, identity_source)
    {
        Ok(data) => data,
        Err(error) => {
            log::warn!(
                target: crate::LOGGER_TARGET,
                "OIDC_TOKEN_VALIDATION request_id={} component=identity_token identity_source={:?} result=failed error={:?}",
                request_id,
                identity_source,
                error
            );
            return Err(map_jwt_error(error));
        }
    };

    let keycloak_access_token = auth
        .keycloak_access_token(session_token)
        .ok_or(AuthError::TokenExpired)?;
    let keycloak_data = match
        auth.validate_keycloak_access_token(&keycloak_access_token, &config.oiclientid)
    {
        Ok(data) => data,
        Err(error) => {
            log::warn!(
                target: crate::LOGGER_TARGET,
                "OIDC_TOKEN_VALIDATION request_id={} component=keycloak_access_token result=failed error={:?}",
                request_id,
                error
            );
            return Err(map_jwt_error(error));
        }
    };

    auth
        .fetch_user_info(
            path,
            &keycloak_access_token,
            crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::userinfourl(config).as_str(),
            request_id
        ).await
        .map_err(AuthError::OtherError)?;

    if !auth.has_valid_user_group(&keycloak_data, &config.oiusergroupkeys) {
        return Err(AuthError::Forbidden);
    }

    let groups = auth
        .extract_user_groups(&keycloak_data, &config.oiusergroupkeys)
        .iter()
        .map(|group| normalize_group_name(group))
        .collect();

    Ok((identity_data, identity_token, groups))
}

fn may_fallback_to_current_access_token(
    refresh_was_proactive: bool,
    refresh_error: &AuthError
) -> bool {
    refresh_was_proactive && matches!(refresh_error, AuthError::RefreshAttemptFailed(_))
}

async fn authenticate_user_from_request(
    request: &Request<'_>
) -> Result<AuthenticateToken, AuthError> {
    let request_id = RequestCorrelation::request_id(request);
    #[cfg(all(feature = "backend-capacity-test", debug_assertions))]
    if is_backend_capacity_test_request(request) {
        return Ok(backend_capacity_test_token());
    }
    let state = request
        .rocket()
        .state::<AppState>()
        .ok_or_else(|| AuthError::OtherError("Application state is unavailable".to_owned()))?;
    let config = state.config();
    let auth = state.auth();

    let session_token = request
        .cookies()
        .get(SID_TOKEN)
        .map(|cookie| cookie.value().trim().to_owned())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            let response = Response {
                body: ResponseBody::Message("Session expired".to_owned()),
            };
            AuthError::OtherError(
                serde_json::to_string(&response).unwrap_or_else(|_| "Session expired".to_owned())
            )
        })?;

    // The test principal is looked up exclusively in the server-side session store. The cookie
    // itself remains an opaque random session identifier and contains no identity or privilege data.
    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    if let Some(principal) = auth.component_test_principal(&session_token) {
        // Test sessions have a fixed absolute lifetime; do not extend the cookie on every request.
        return Ok(AuthenticateToken {
            user_id: principal.user_id,
            session_key: crate::ApiHelper::SessionContext::opaque_session_id(&session_token),
            username: principal.username,
            given_name: principal.given_name,
            family_name: principal.family_name,
            ldap_token: String::new(),
            groups: normalize_groups(principal.groups),
            component_test_session: true,
        });
    }

    let path = state.deployment_path();

    let refresh_was_proactive = auth.should_refresh_session_tokens(&session_token);
    let validation_result = if refresh_was_proactive {
        Err(AuthError::TokenExpired)
    } else {
        validate_session(state, &path, &session_token, request_id).await
    };

    let auth_token_result = match validation_result {
        Ok((jwt, token, groups)) =>
            Ok(
                build_authenticate_token(
                    auth,
                    jwt,
                    token,
                    groups,
                    &session_token,
                    &config.oiuserkeys,
                    request_id
                )
            ),
        Err(AuthError::TokenExpired) => {
            match auth.refresh(&path, &session_token, request_id).await {
                Ok(_) => {
                    validate_session(state, &path, &session_token, request_id).await.map(
                        |(jwt, token, groups)| {
                            build_authenticate_token(
                                auth,
                                jwt,
                                token,
                                groups,
                                &session_token,
                                &config.oiuserkeys,
                                request_id
                            )
                        }
                    )
                }
                Err(refresh_error) if
                    may_fallback_to_current_access_token(refresh_was_proactive, &refresh_error)
                => {
                    log::warn!(
                        target: crate::LOGGER_TARGET,
                        "AUTHENTICATION_REFRESH_FALLBACK request_id={} error={:?}",
                        request_id,
                        refresh_error
                    );
                    validate_session(state, &path, &session_token, request_id).await.map(
                        |(jwt, token, groups)| {
                            build_authenticate_token(
                                auth,
                                jwt,
                                token,
                                groups,
                                &session_token,
                                &config.oiuserkeys,
                                request_id
                            )
                        }
                    )
                }
                Err(refresh_error) => Err(refresh_error),
            }
        }
        Err(error) => Err(error),
    };

    match auth_token_result {
        Ok(auth_token) => {
            request.cookies().add(state.cookie_policy().session_cookie(&session_token));
            Ok(auth_token)
        }
        Err(error) => {
            auth.logout(Some(&session_token));
            request.cookies().add(state.cookie_policy().removal_cookie());
            Err(error)
        }
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for &'r AuthenticateToken {
    type Error = AuthError;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        match authenticate_user_from_request(request).await {
            Ok(user) => Outcome::Success(request.local_cache(|| user)),
            Err(error) =>
                match error {
                    AuthError::MissingToken => Outcome::Forward(Status::Unauthorized),
                    AuthError::Forbidden => Outcome::Error((Status::Forbidden, error)),
                    _ => Outcome::Error((Status::Unauthorized, error)),
                }
        }
    }
}

#[cfg(test)]
mod refresh_behavior_tests {
    use super::may_fallback_to_current_access_token;
    use crate::ApiHelper::RequestGuards::AuthError;

    #[test]
    fn fallback_is_only_allowed_for_proactive_refresh_unavailability() {
        let refresh_failed = AuthError::RefreshAttemptFailed(
            "IdP temporarily unavailable".to_owned()
        );
        assert!(may_fallback_to_current_access_token(true, &refresh_failed));
        assert!(!may_fallback_to_current_access_token(false, &refresh_failed));
    }

    #[test]
    fn fallback_is_not_allowed_for_invalid_expired_or_forbidden_tokens() {
        assert!(!may_fallback_to_current_access_token(true, &AuthError::TokenExpired));
        assert!(!may_fallback_to_current_access_token(true, &AuthError::InvalidToken));
        assert!(!may_fallback_to_current_access_token(true, &AuthError::Forbidden));
        assert!(
            !may_fallback_to_current_access_token(
                true,
                &AuthError::OtherError("validation failed".to_owned())
            )
        );
    }
}

#[cfg(all(test, feature = "backend-capacity-test", debug_assertions))]
mod backend_capacity_resource_path_tests {
    use super::capacity_test_resource_path;

    #[test]
    fn matches_exact_patient_list_path_without_base_extension() {
        assert_eq!(capacity_test_resource_path("/getPatientList", None), "/getPatientList");
        assert_eq!(capacity_test_resource_path("/getPatientList/", Some("/")), "/getPatientList");
    }

    #[test]
    fn removes_configured_base_extension() {
        assert_eq!(
            capacity_test_resource_path("/api/getPatientList", Some("/api/")),
            "/getPatientList"
        );
    }

    #[test]
    fn does_not_match_a_similar_prefix_or_other_endpoint() {
        assert_eq!(
            capacity_test_resource_path("/api/getPatientListExtra", Some("/api")),
            "/getPatientListExtra"
        );
        assert_eq!(
            capacity_test_resource_path("/api/persistPatient", Some("/api")),
            "/persistPatient"
        );
    }
}
