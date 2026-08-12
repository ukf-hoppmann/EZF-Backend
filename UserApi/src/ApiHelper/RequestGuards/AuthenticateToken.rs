/// Handles JWT-based authentication and session management for incoming requests.
///
/// This module provides token validation, session renewal, and user authentication
/// via OpenID Connect (Keycloak) integration. It implements Rocket's `FromRequest` guard
/// to automatically authenticate users on protected endpoints.
///
/// # Key Types
///
/// - `AuthenticateToken`: Contains authenticated user information including ID, username,
///   groups, and LDAP token.
///
/// # Main Functions
///
/// - `authenticate_user_from_request`: Validates session cookies, refreshes expired tokens,
///   and returns an authenticated user or auth error.
/// - `validate_session`: Validates identity and Keycloak access tokens, verifies user group
///   membership, and extracts user group information.
/// - `build_authenticate_token`: Constructs an `AuthenticateToken` from JWT data and user details.
/// - `renew_session_cookie`: Updates session cookie expiration time based on configuration.
/// - `map_jwt_error`: Maps JWT validation errors to application-specific `AuthError` types.
///
/// # Features
///
/// - Session validation against configured identity provider
/// - Automatic token refresh using server-side refresh tokens
/// - Session cookie management with secure, HTTP-only, and SameSite attributes
/// - User group extraction and normalization
/// - Logout on authentication failure
/// - OpenAPI integration for request guard documentation
///
/// # Errors
///
/// Authentication can fail with various `AuthError` types:
/// - `TokenExpired`: Session or access token has expired
/// - `InvalidToken`: Token format or signature is invalid
/// - `Forbidden`: User does not belong to required groups
/// - `OtherError`: Catch-all for other validation failures
use crate::ApiHelper::{
    ApiCallsForVariantFilter,
    RequestGuards::{
        AuthError,
        AuthenticateManager::{ AuthenticateTokenFactory, normalize_group_name },
        Response,
        ResponseBody,
    },
};
use Common::{
    Helper::Functions::getHomeDir,
    Net::{ AUTHORIZATION_BEARER_HEADER, JSON_HEADER },
    User::SID_TOKEN,
};
use Entities::Data::ConfigCore::MainConfig;
use Infrastructure::MainSetup::MainConfigFactory;
use chrono::{ Duration, Utc };
use dyn_fmt::AsStrFormatExt;
use jsonwebtoken::{ errors::ErrorKind, TokenData };
use rocket::{ http::{ Cookie, CookieJar, SameSite, Status }, time::OffsetDateTime };
use rocket::request::{ FromRequest, Outcome };
use rocket::Request;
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
}

#[cfg(feature = "login_required")]
impl<'r> OpenApiFromRequest<'r> for &'r AuthenticateToken {
    fn from_request_input(
        _gen: &mut rocket_okapi::r#gen::OpenApiGenerator,
        _name: String,
        _required: bool
    ) -> rocket_okapi::Result<RequestHeaderInput> {
        Ok(RequestHeaderInput::None)
    }
}

fn map_jwt_error(error: ErrorKind) -> AuthError {
    match error {
        ErrorKind::ExpiredSignature => AuthError::TokenExpired,
        ErrorKind::InvalidToken => AuthError::InvalidToken,
        ErrorKind::InvalidKeyFormat => AuthError::InvalidToken,
        ErrorKind::InvalidSignature => AuthError::InvalidToken,
        ErrorKind::InvalidIssuer => AuthError::InvalidToken,
        ErrorKind::InvalidAudience => AuthError::InvalidToken,
        ErrorKind::InvalidAlgorithm => AuthError::InvalidToken,
        other => AuthError::OtherError(format!("JWT validation failed: {other:?}")),
    }
}

fn renew_session_cookie(main_config: &MainConfig, cookies: &CookieJar<'_>, session_token: &str) {
    let expire = Utc::now() + Duration::seconds(main_config.cookieExpireSeconds);
    let d_offset = OffsetDateTime::from_unix_timestamp(expire.timestamp()).ok();
    let cookie = Cookie::build((SID_TOKEN, session_token.to_owned()))
        .path("/")
        .domain(main_config.domain.clone().unwrap_or_default())
        .secure(main_config.secureCookie)
        .http_only(main_config.httpOnlyCookie)
        .same_site(SameSite::Lax)
        .expires(d_offset)
        .build();

    cookies.add(cookie);
}

async fn validate_session(
    path: &PathBuf,
    session_token: &str,
    main_config: &MainConfig
) -> Result<(TokenData<HashMap<String, Value>>, String, Vec<String>), AuthError> {
    let (audience, identity_token, identity_source) = AuthenticateTokenFactory::GetIdentityToken(
        session_token
    ).ok_or(AuthError::TokenExpired)?;

    let identity_data = AuthenticateTokenFactory::ValidateIdentityToken(
        &identity_token,
        &audience,
        identity_source
    ).map_err(map_jwt_error)?;

    let keycloak_access_token = AuthenticateTokenFactory::GetKeycloakAccessToken(
        session_token
    ).ok_or(AuthError::TokenExpired)?;
    let keycloak_data = AuthenticateTokenFactory::ValidateKeycloakAccessToken(
        &keycloak_access_token,
        &main_config.oiclientid
    ).map_err(map_jwt_error)?;

    super
        ::get_oi_endpoint::<super::AuthenticateManager::UserInfo>(
            path,
            JSON_HEADER,
            &AUTHORIZATION_BEARER_HEADER.format(&[&keycloak_access_token]),
            super::AuthHelper::AuthHelper::userinfourl().as_str()
        ).await
        .or_else(|e| Err::<_, AuthError>(AuthError::OtherError(e)))?;

    if !AuthenticateTokenFactory::HasValidUserGroup(&keycloak_data, &main_config.oiusergroupkeys) {
        return Err(AuthError::Forbidden);
    }

    let groups = AuthenticateTokenFactory::ExtractUserGroups(
        &keycloak_data,
        &main_config.oiusergroupkeys
    )
        .iter()
        .map(|group| normalize_group_name(group))
        .collect();

    Ok((identity_data, identity_token, groups))
}

fn build_authenticate_token(
    jwt: TokenData<HashMap<String, Value>>,
    token: String,
    groups: Vec<String>,
    session_token: &str,
    main_config: &MainConfig
) -> AuthenticateToken {
    let user_id = AuthenticateTokenFactory::GetUserIdentifier(&jwt, &main_config.oiuserkeys);
    let username = user_id
        .split_once(',')
        .map(|(username, _)| username.to_string())
        .unwrap_or_else(|| user_id.clone());
    let (given_name, family_name) = AuthenticateTokenFactory::CreateUserFirstLastName(
        &jwt,
        &main_config.oiuserkeys
    );

    Common::Logging::Logger::Log::Dump(
        "Validation of user {} successfully done.",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", &username)]
    );

    let session_key = ApiCallsForVariantFilter::session_cache_key(session_token);
    AuthenticateToken {
        user_id,
        session_key,
        username,
        given_name,
        family_name,
        ldap_token: token,
        groups,
    }
}

async fn authenticate_user_from_request<'r>(
    request: &Request<'r>
) -> Result<AuthenticateToken, AuthError> {
    let ref main_config = MainConfigFactory::get_config();
    let session_token = request
        .cookies()
        .get(SID_TOKEN)
        .map(|cookie| cookie.value().trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            let response = Response {
                body: ResponseBody::Message("Session expired".to_string()),
            };
            AuthError::OtherError(
                serde_json::to_string(&response).unwrap_or_else(|_| "Session expired".to_string())
            )
        })?;

    let mut path: PathBuf = std::path::PathBuf::from(getHomeDir());
    path.push(&main_config.deploymentlocation);

    let validation_result = if AuthenticateTokenFactory::ShouldRefreshAccessToken(&session_token) {
        Err(AuthError::TokenExpired)
    } else {
        validate_session(&path, &session_token, main_config).await
    };

    let auth_token_result = match validation_result {
        Ok((jwt, token, groups)) => {
            let authentication_token = build_authenticate_token(
                jwt,
                token,
                groups,
                &session_token,
                main_config
            );
            renew_session_cookie(main_config, request.cookies(), &session_token);
            return Ok(authentication_token);
        }
        Err(AuthError::TokenExpired) => {
            // Continue with the server-side refresh flow.
            match AuthenticateTokenFactory::Refresh(&path, &session_token).await {
                Ok((_resource, _token)) => {
                    renew_session_cookie(main_config, request.cookies(), &session_token);
                    match validate_session(&path, &session_token, main_config).await {
                        Ok((jwt, token, groups)) => {
                            Ok(
                                build_authenticate_token(
                                    jwt,
                                    token,
                                    groups,
                                    &session_token,
                                    main_config
                                )
                            )
                        }
                        Err(e) => Err(e),
                    }
                }
                Err(e) => Err(e),
            }
        }
        Err(e) => Err(e),
    };

    let result = match auth_token_result {
        Ok(auth_token) => Ok(auth_token),
        Err(error) => {
            AuthenticateTokenFactory::Logout(request.cookies());
            Err(error)
        }
    };

    result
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
