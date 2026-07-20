/// Handles user authentication via LDAP/Keycloak tokens extracted from session cookies.
///
/// This module provides the `AuthenticateToken` struct and request guard implementation
/// for extracting and validating user authentication data from HTTP requests.
///
/// # Authentication Flow
///
/// The authentication process follows these steps:
///
/// 1. Extracts the session token from the `SID_TOKEN` cookie
/// 2. Decodes the LDAP token using the Keycloak public key
/// 3. Validates user groups against configured group requirements
/// 4. If token is expired, attempts server-side token refresh
/// 5. Returns authenticated user data or appropriate authentication error
///
/// # Token Validation
///
/// - **JWT Decoding**: Uses `UserAuthManager::decoder()` to validate token signatures
/// - **Group Validation**: Ensures user belongs to at least one required group
/// - **Expiration Handling**: Automatically attempts refresh on expired tokens
/// - **Error Mapping**: Converts JWT errors to appropriate `AuthError` variants
///
/// # OpenAPI Integration
///
/// When the "login_required" feature is enabled, the struct implements `OpenApiFromRequest`
/// to exclude the authentication token from generated OpenAPI documentation headers.
///
/// # Rocket Integration
///
/// Implements `FromRequest` to enable use as a request guard in Rocket handlers.
/// Returns appropriate HTTP status codes:
/// - `200 OK`: Successful authentication
/// - `401 Unauthorized`: Missing or invalid token
/// - `403 Forbidden`: User lacks required group membership
use crate::ApiHelper::RequestGuards::{
    AuthError,
    AuthenticateManager::{ getKeycloakTokenData, normalize_group_name },
    IdentitySource,
    Response,
    ResponseBody,
};
use Common::{
    Helper::Functions::getHomeDir,
    User::{ SID_TOKEN, UserAuthManager::UserAuthManager },
};
use Entities::Data::ConfigCore::MainConfig;
use Infrastructure::MainSetup::MainConfigFactory;
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::TokenData;
use rocket::http::Status;
use rocket::request::{ FromRequest, Outcome };
use rocket::Request;
use rocket_okapi::request::{ OpenApiFromRequest, RequestHeaderInput };
use serde_json::Value;
use std::collections::HashMap;
use crate::ApiHelper::RequestGuards::AuthenticateManager::AuthenticateTokenFactory;

#[derive(Debug, Clone)]
pub struct AuthenticateToken {
    pub user_id: String,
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
    ) -> rocket_okapi::Result<rocket_okapi::request::RequestHeaderInput> {
        Ok(RequestHeaderInput::None)
    }
}

async fn authenticate_user_from_request<'r>(
    request: &Request<'r>
) -> Result<AuthenticateToken, AuthError> {
    fn get_decoded_tokens(
        ld_token: &str,
        clientid: &str,
        main_config: &MainConfig
    ) -> Result<TokenData<HashMap<String, Value>>, jsonwebtoken::errors::Error> {
        let tokens = match IdentitySource::from_configuration(main_config) {
            IdentitySource::LdapBoundary => {
                let jwtResult = UserAuthManager::decoder(
                    ld_token,
                    clientid,
                    &AuthenticateTokenFactory::GetOiPublicKey()
                );
                let tokens = match jwtResult.as_ref() {
                    Ok(jwt) => Ok(jwt.clone()),
                    Err(_) => Err(ErrorKind::from(jwtResult.err().unwrap()).into()),
                };

                tokens
            }
            IdentitySource::Keycloak => {
                getKeycloakTokenData(ld_token).ok_or(
                    jsonwebtoken::errors::ErrorKind::InvalidToken.into()
                )
            }
            IdentitySource::Auto => {
                let jwtResult = UserAuthManager::decoder(
                    ld_token,
                    clientid,
                    &AuthenticateTokenFactory::GetOiPublicKey()
                );
                let tokens = match jwtResult.as_ref() {
                    Ok(jwt) => Ok(jwt.clone()),
                    Err(_) => {
                        getKeycloakTokenData(ld_token).ok_or(
                            jsonwebtoken::errors::ErrorKind::InvalidToken.into()
                        )
                    }
                };

                tokens
            }
        };

        tokens
    }

    fn map_jwt_error(err: jsonwebtoken::errors::Error) -> AuthError {
        match err.kind() {
            jsonwebtoken::errors::ErrorKind::ExpiredSignature => AuthError::TokenExpired,
            jsonwebtoken::errors::ErrorKind::InvalidToken => AuthError::InvalidToken,
            _ => AuthError::OtherError(format!("{}", err)),
        }
    }

    let main_config = MainConfigFactory::getConfig();
    let cookie = match request.cookies().get(SID_TOKEN) {
        Some(cookie) => cookie,
        None => {
            let response = Response {
                body: ResponseBody::Message(format!("Session expired")),
            };
            return Err(AuthError::OtherError(serde_json::to_string(&response).unwrap()));
        }
    };

    let cookieValue = cookie.value().to_string();
    let cookieItems = cookieValue.split(';').collect::<Vec<_>>();
    let session_token = *cookieItems.last().unwrap_or(&"");

    if session_token.is_empty() {
        return Err(AuthError::MissingToken);
    }

    let validate_keycloak_user_groups = |session_token: &str| -> Result<Vec<String>, AuthError> {
        let keycloak_access_token = AuthenticateTokenFactory::GetKeycloakAccessToken(
            session_token
        ).ok_or(AuthError::MissingToken)?;

        let keycloak_tokendata = match getKeycloakTokenData(&keycloak_access_token) {
            Some(jwt) => jwt,
            None => {
                return Err(AuthError::InvalidToken);
            }
        };

        let groups = AuthenticateTokenFactory::ExtractUserGroups(
            &keycloak_tokendata,
            &main_config.oiusergroupkeys
        )
            .iter()
            .map(|group| normalize_group_name(group))
            .collect();

        if
            !AuthenticateTokenFactory::HasValidUserGroup(
                &keycloak_tokendata,
                &main_config.oiusergroupkeys
            )
        {
            return Err(AuthError::Forbidden);
        }

        Ok(groups)
    };

    let build_authenticate_token = |
        jwt: TokenData<HashMap<String, Value>>,
        token: String,
        groups: Vec<String>
    | -> Result<AuthenticateToken, AuthError> {
        let user_id = AuthenticateTokenFactory::GetUserIdentifier(&jwt, &main_config.oiuserkeys);

        let username = user_id
            .split_once(',')
            .map(|(username, _)| username.to_string())
            .unwrap_or_else(|| user_id.clone());

        let (given_name, family_name) = {
            let (given, family) = AuthenticateTokenFactory::CreateUserFirstLastName(
                &jwt,
                &main_config.oiuserkeys
            );
            (given.to_string(), family.to_string())
        };

        Common::Logging::Logger::Log::Dump(
            "Validation of user {} successfully done.",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&format!("\x1b[31m{}\x1b[0m", &username)]
        );

        Ok(AuthenticateToken {
            user_id,
            username,
            given_name,
            family_name,
            ldap_token: token,
            groups,
        })
    };

    let token_result = match IdentitySource::from_configuration(&main_config) {
        IdentitySource::LdapBoundary | IdentitySource::Auto => {
            AuthenticateTokenFactory::GetLdapAccessToken(session_token)
        }
        IdentitySource::Keycloak =>
            AuthenticateTokenFactory::GetKeycloakAccessToken(session_token).map(|token| (
                main_config.oiclientid.clone(),
                token,
            )),
    };

    if let Some((clientid, token)) = token_result.as_ref() {
        match get_decoded_tokens(token, clientid, &main_config) {
            Ok(jwt) => {
                match validate_keycloak_user_groups(session_token) {
                    Ok(groups) => {
                        return build_authenticate_token(jwt, token.clone(), groups);
                    }
                    Err(AuthError::TokenExpired) => {
                        // Continue with the server-side refresh flow below.
                    }
                    Err(err) => {
                        AuthenticateTokenFactory::Logout(request.cookies());
                        return Err(err);
                    }
                }
            }
            Err(err) => {
                if err.kind() != &jsonwebtoken::errors::ErrorKind::ExpiredSignature {
                    AuthenticateTokenFactory::Logout(request.cookies());
                    return Err(map_jwt_error(err));
                }

                // Continue with the server-side refresh flow below.
            }
        }
    }

    let mut path = std::path::PathBuf::from(getHomeDir());
    path.push(main_config.deploymentlocation.clone());

    match AuthenticateTokenFactory::Refresh(&path, session_token).await {
        Ok((clientid, token)) => {
            match get_decoded_tokens(&token, &clientid, &main_config) {
                Ok(jwt) => {
                    match validate_keycloak_user_groups(session_token) {
                        Ok(groups) => build_authenticate_token(jwt, token, groups),
                        Err(err) => {
                            AuthenticateTokenFactory::Logout(request.cookies());
                            Err(err)
                        }
                    }
                }
                Err(err) => {
                    AuthenticateTokenFactory::Logout(request.cookies());
                    Err(map_jwt_error(err))
                }
            }
        }
        Err(err) => {
            AuthenticateTokenFactory::Logout(request.cookies());
            Err(err)
        }
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for &'r AuthenticateToken {
    type Error = AuthError;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let auth_result = authenticate_user_from_request(request).await;

        match auth_result {
            Ok(user) => Outcome::Success(request.local_cache(|| user)),
            Err(err) => {
                let outcome = match err {
                    AuthError::MissingToken => Outcome::Forward(Status::Unauthorized),
                    AuthError::Forbidden => Outcome::Error((Status::Forbidden, err)),
                    _ => Outcome::Error((Status::Unauthorized, err)),
                };
                outcome
            }
        }
    }
}
