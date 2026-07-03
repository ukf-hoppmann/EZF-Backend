use crate::ApiHelper::RequestGuards::{ AuthError, Response, ResponseBody };
use Common::{
    Helper::Functions::getHomeDir,
    User::{ SID_TOKEN, UserAuthManager::UserAuthManager },
};
use Infrastructure::MainSetup::MainConfigFactory;
use jsonwebtoken::TokenData;
use jsonwebtoken::errors::ErrorKind;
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
        clientid: &str
    ) -> Result<TokenData<HashMap<String, Value>>, jsonwebtoken::errors::Error> {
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

    let build_authenticate_token = |jwt: TokenData<HashMap<String, Value>>, token: String| -> Result<AuthenticateToken, AuthError> {
        let user_id = AuthenticateTokenFactory::GetUserIdentifier(
            &jwt,
            &main_config.oiuserkeys
        );

        let username = user_id.split_once(',').unwrap().0.to_string();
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
        })
    };

    let token_result = AuthenticateTokenFactory::GetToken(session_token);
    if let Some((clientid, token)) = token_result.as_ref() {
        match get_decoded_tokens(token, clientid) {
            Ok(jwt) => return build_authenticate_token(jwt, token.clone()),
            Err(err) => {
                if err.kind() != &jsonwebtoken::errors::ErrorKind::ExpiredSignature {
                    AuthenticateTokenFactory::Logout(request.cookies());
                    return Err(map_jwt_error(err));
                }
            }
        }
    }

    let mut path = std::path::PathBuf::from(getHomeDir());
    path.push(main_config.deploymentlocation.clone());

    match AuthenticateTokenFactory::Refresh(&path, session_token).await {
        Ok((clientid, token)) => {
            match get_decoded_tokens(&token, &clientid) {
                Ok(jwt) => build_authenticate_token(jwt, token),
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
                let outcome = if err == AuthError::MissingToken {
                    Outcome::Forward(Status::Unauthorized)
                } else {
                    Outcome::Error((Status::Unauthorized, err))
                };
                outcome
            }
        }
    }
}
