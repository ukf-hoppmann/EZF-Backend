//! JWT/session authentication guard backed by the API `AppState`.
//!
//! All request-time configuration and mutable session state is obtained from `AppState`; the
//! request guard does not read process-wide configuration or global authentication singletons.

use crate::ApiHelper::{
    AppState::AppState,
    Http::{ AUTHORIZATION_BEARER_HEADER, JSON_HEADER },
    RequestGuards::{
        AuthError,
        AuthenticateManager::{ AuthService, normalize_group_name },
        Response,
        ResponseBody,
    },
};
use crate::ApiHelper::RequestGuards::SID_TOKEN;
use dyn_fmt::AsStrFormatExt;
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
    userkeys: &str
) -> AuthenticateToken {
    let user_id = auth.get_user_identifier(&jwt, userkeys);
    let username = user_id
        .split_once(',')
        .map(|(username, _)| username.to_owned())
        .unwrap_or_else(|| user_id.clone());
    let (given_name, family_name) = auth.create_user_first_last_name(&jwt, userkeys);

    log::debug!(
        target: crate::LOGGER_TARGET,
        "Validation of user {} successfully done.",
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
    }
}

async fn validate_session(
    state: &AppState,
    path: &PathBuf,
    session_token: &str
) -> Result<(TokenData<HashMap<String, Value>>, String, Vec<String>), AuthError> {
    let auth = state.auth();
    let config = state.config();

    let (audience, identity_token, identity_source) = auth
        .identity_token(session_token)
        .ok_or(AuthError::TokenExpired)?;

    let identity_data = auth
        .validate_identity_token(&identity_token, &audience, identity_source)
        .map_err(map_jwt_error)?;

    let keycloak_access_token = auth
        .keycloak_access_token(session_token)
        .ok_or(AuthError::TokenExpired)?;
    let keycloak_data = auth
        .validate_keycloak_access_token(&keycloak_access_token, &config.oiclientid)
        .map_err(map_jwt_error)?;

    crate::ApiHelper::RequestGuards
        ::get_oi_endpoint::<crate::ApiHelper::RequestGuards::AuthenticateManager::UserInfo>(
            config,
            path,
            JSON_HEADER,
            &AUTHORIZATION_BEARER_HEADER.format(&[&keycloak_access_token]),
            crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::userinfourl(config).as_str()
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

async fn authenticate_user_from_request(
    request: &Request<'_>
) -> Result<AuthenticateToken, AuthError> {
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

    let path = state.deployment_path();

    let validation_result = if auth.should_refresh_access_token(&session_token) {
        Err(AuthError::TokenExpired)
    } else {
        validate_session(state, &path, &session_token).await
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
                    &config.oiuserkeys
                )
            ),
        Err(AuthError::TokenExpired) => {
            auth.refresh(&path, &session_token).await?;
            validate_session(state, &path, &session_token).await.map(|(jwt, token, groups)| {
                build_authenticate_token(
                    auth,
                    jwt,
                    token,
                    groups,
                    &session_token,
                    &config.oiuserkeys
                )
            })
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
