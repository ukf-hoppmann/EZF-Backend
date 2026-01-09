/// Request guard for validating JWT tokens in Rocket requests.
///
/// This module provides the `JwToken` request guard, which is responsible for extracting and validating
/// JWT tokens from incoming requests. It supports user group validation and handles various error cases,
/// such as expired or invalid tokens. The guard relies on configuration provided by `MainConfig` and
/// interacts with the `JwTokenFactory` and `UserAuthManager` for token decoding and validation.
///
/// # Features
/// - Only available when the `no_ux_testing` feature is enabled.
/// - Validates JWT tokens from session cookies.
/// - Checks user group membership if enabled in configuration.
/// - Logs validation attempts and errors.
/// - Handles token expiration and invalid tokens by logging out the user and returning appropriate error responses.
///
/// # Types
/// - `JwToken<'r>`: Holds validated user and token information extracted from the JWT.
/// - `ResponseBody` and `Response`: Used for error responses in case of validation failures.
///
/// # Errors
/// Returns a `NetworkResponse` error outcome if:
/// - The session is expired or missing.
/// - The JWT token is expired, invalid, or fails user group validation.
/// - The database is not running or the user is not signed in.
///
/// # Example
/// ```rust
/// #[get("/protected")]
/// async fn protected_route(token: JwToken<'_>) -> String {
///     // Access user info from token
///     format!("Welcome, {}", (token.0).1 .0)
/// }
/// ```
use crate::ApiHelper::RequestGuards::JwTokenManager::JwTokenFactory;
use crate::ApiHelper::RequestGuards::NetworkResponse::NetworkResponse;
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::TokenData;
use rocket::http::Status;
use rocket::request::{FromRequest, Outcome};
use rocket::serde::Serialize;
use rocket::Request;
use rocket_okapi::request::{OpenApiFromRequest, RequestHeaderInput};
use serde_json::Value;
use std::collections::HashMap;
use Common::Helper::Functions::to_static_str;
use Common::User::UserAuthManager::UserAuthManager;
use Entities::Data::ConfigCore::MainConfig;
use Infrastructure::MainSetup::MainConfigFactory;

#[cfg(feature = "no_ux_testing")]
#[derive(Serialize)]
pub enum ResponseBody {
    Message(String),
}

#[cfg(feature = "no_ux_testing")]
#[derive(Serialize)]
#[serde(crate = "rocket::serde")]
pub struct Response {
    pub body: ResponseBody,
}

#[cfg(feature = "no_ux_testing")]
#[derive(Debug)]
pub struct JwToken<'r>(pub ((&'r str, &'r str), (&'r str, (&'r str, &'r str))));

#[cfg(feature = "no_ux_testing")]
impl<'r> OpenApiFromRequest<'r> for JwToken<'r> {
    fn from_request_input(
        _gen: &mut rocket_okapi::r#gen::OpenApiGenerator,
        _name: String,
        _required: bool,
    ) -> rocket_okapi::Result<rocket_okapi::request::RequestHeaderInput> {
        Ok(RequestHeaderInput::None)
    }
}

#[cfg(feature = "no_ux_testing")]
#[rocket::async_trait]
impl<'r> FromRequest<'r> for JwToken<'r> {
    type Error = NetworkResponse;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, NetworkResponse> {
        fn is_valid(
            key: &str,
            mainConfig: &MainConfig,
        ) -> Result<TokenData<HashMap<String, Value>>, jsonwebtoken::errors::Error> {
            let jwtResult = UserAuthManager::decoder(
                key,
                &mainConfig.oiaudienceid,
                &JwTokenFactory::GetOiPublicKey(),
            );
            if let Ok(jwt) = jwtResult.as_ref() {
                if !mainConfig.usergroupsupport
                    || JwTokenFactory::HasValidUserGroup(jwt, &mainConfig.oiusergroupkeys)
                {
                    return Ok(jwt.clone());
                } else {
                    let params: Vec<&str> = mainConfig.oiuserkeys.split(';').collect();
                    let user = jwt.claims[params[1]].as_str().unwrap();
                    Common::Logging::Logger::Log::Dump(
                        "Validation of usergroup for user {} has failed!",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Error,
                        &[&format!("\x1b[31m{}\x1b[0m", user,)],
                    );
                    return Err(ErrorKind::MissingRequiredClaim(user.to_string()).into());
                }
            }
            Err(ErrorKind::from(jwtResult.err().unwrap()).into())
        }

        let mainConfig = MainConfigFactory::getConfig();
        let isExpired = request
            .cookies()
            .get(&Common::User::SESSIONID.to_lowercase())
            .map(|cookie| {
                let exp = cookie.expires();
                if exp.is_none() {
                    return Outcome::Success(Status::Ok);
                } else {
                    return Outcome::Error((
                        Status::Unauthorized,
                        NetworkResponse::Unauthorized(String::default()),
                    ));
                }
            });

        let result;
        if isExpired.is_some() && isExpired.unwrap().is_success() {
            result = request.cookies().get(&Common::User::SESSIONID.to_lowercase()).map_or(
                Outcome::Forward(Status::Unauthorized),
                |cookie| {
                    let cookieValue = cookie.value().to_string();
                    let sessionId = cookieValue.split_once(';').unwrap_or_default().0;
                    let tokenOption = JwTokenFactory::GetToken(sessionId);
                    if let Some(token) = tokenOption {
                        Common::Logging::Logger::Log::Dump(
                            "Session id: {}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[&format!("\x1b[34m{}\x1b[0m", sessionId)],
                        );
                        match is_valid(&token, &mainConfig) {
                            Ok(jwt) => {
                                let userident = JwTokenFactory::GetUserIdentifier(
                                    &jwt,
                                    mainConfig.usergroupsupport,
                                    &mainConfig.oiuserkeys,
                                    &mainConfig.oiusergroupkeys,
                                );

                                let username = userident.split_once(',').unwrap().0.to_string();
                                let firstlastName = JwTokenFactory::CreateUserFirstLastName(
                                    &jwt,
                                    &mainConfig.oiuserkeys,
                                );

                                Common::Logging::Logger::Log::Dump(
                                    "Validation of user {} successfully done.",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Debug,
                                    &[&format!("\x1b[31m{}\x1b[0m", &username)],
                                );

                                return Outcome::Success(JwToken((
                                    (to_static_str(userident), to_static_str(token)),
                                    (to_static_str(username), firstlastName),
                                )));
                            }
                            Err(err) => match &err.kind() {
                                jsonwebtoken::errors::ErrorKind::ExpiredSignature => {
                                    JwTokenFactory::Logout(
                                        &token,
                                        request.cookies(),
                                        &mainConfig.oiaudienceid,
                                    );
                                    let response = Response {
                                        body: ResponseBody::Message(format!(
                                            "Error validating JWT token - Expired Token"
                                        )),
                                    };
                                    return Outcome::Error((
                                        Status::Unauthorized,
                                        NetworkResponse::Unauthorized(
                                            serde_json::to_string(&response).unwrap(),
                                        ),
                                    ));
                                }
                                jsonwebtoken::errors::ErrorKind::InvalidToken => {
                                    JwTokenFactory::Logout(
                                        &token,
                                        request.cookies(),
                                        &mainConfig.oiaudienceid,
                                    );
                                    let response = Response {
                                        body: ResponseBody::Message(format!(
                                            "Error validating JWT token - Invalid Token"
                                        )),
                                    };
                                    return Outcome::Error((
                                        Status::Unauthorized,
                                        NetworkResponse::Unauthorized(
                                            serde_json::to_string(&response).unwrap(),
                                        ),
                                    ));
                                }
                                _ => {
                                    JwTokenFactory::Logout(
                                        &token,
                                        request.cookies(),
                                        &mainConfig.oiaudienceid,
                                    );
                                    let response = Response {
                                        body: ResponseBody::Message(format!(
                                            "Error validating JWT token - {}",
                                            err
                                        )),
                                    };
                                    return Outcome::Error((
                                        Status::Unauthorized,
                                        NetworkResponse::Unauthorized(
                                            serde_json::to_string(&response).unwrap(),
                                        ),
                                    ));
                                }
                            },
                        }
                    }
                    Outcome::Error((
                        Status::ProxyAuthenticationRequired,
                        NetworkResponse::ProxyRequired(
                            serde_json::to_string(&format!(
                                "Host error: Is the database for {} possibly not running or you're not signed in?",
                                request.host().unwrap().domain().to_string()
                            ))
                            .unwrap(),
                        ),
                    ))
                },
            );
        } else {
            let response = Response {
                body: ResponseBody::Message(format!("Session expired")),
            };
            result = Outcome::Error((
                Status::Unauthorized,
                NetworkResponse::Unauthorized(serde_json::to_string(&response).unwrap()),
            ));
        }

        result
    }
}
