//! Rocket request guard for authenticated users.
//!
//! Session identifiers are opaque server-side references. Both the stored
//! identity token and the associated Keycloak access token are cryptographically
//! verified on every request before user claims or group memberships are used.
use crate::ApiHelper::RequestGuards::{
    AuthError,
    AuthenticateManager::{ normalize_group_name, AuthenticateTokenFactory },
    Response,
    ResponseBody,
};
use Common::{ Helper::Functions::getHomeDir, User::SID_TOKEN };
use Entities::Data::ConfigCore::MainConfig;
use Infrastructure::MainSetup::MainConfigFactory;
use jsonwebtoken::{ errors::ErrorKind, TokenData };
use rocket::http::Status;
use rocket::request::{ FromRequest, Outcome };
use rocket::Request;
use rocket_okapi::request::{ OpenApiFromRequest, RequestHeaderInput };
use serde_json::Value;
use std::collections::HashMap;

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
        ErrorKind::InvalidKeyFormat => AuthError::TokenExpired,
        other => AuthError::OtherError(format!("JWT validation failed: {other:?}")),
    }
}

fn validate_session(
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

    AuthenticateToken {
        user_id,
        session_key: crate::ApiHelper::SnvLoad::session_cache_key(session_token),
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

    match validate_session(&session_token, main_config) {
        Ok((jwt, token, groups)) => {
            return Ok(build_authenticate_token(
                jwt,
                token,
                groups,
                &session_token,
                main_config,
            ));
        }
        Err(AuthError::TokenExpired) => {
            // Continue with the server-side refresh flow.
        }
        Err(error) => {
            AuthenticateTokenFactory::Logout(request.cookies());
            return Err(error);
        }
    }

    let mut path = std::path::PathBuf::from(getHomeDir());
    path.push(&main_config.deploymentlocation);

    if let Err(error) = AuthenticateTokenFactory::Refresh(&path, &session_token).await {
        AuthenticateTokenFactory::Logout(request.cookies());
        return Err(error);
    }

    match validate_session(&session_token, main_config) {
        Ok((jwt, token, groups)) => {
            Ok(build_authenticate_token(
                jwt,
                token,
                groups,
                &session_token,
                main_config,
            ))
        }
        Err(error) => {
            AuthenticateTokenFactory::Logout(request.cookies());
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
