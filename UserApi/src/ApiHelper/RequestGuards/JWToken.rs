use crate::ApiHelper::RequestGuards::JwTokenManager::JwTokenFactory;
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::TokenData;
use rocket::http::Status;
use rocket::request::{FromRequest, Outcome};
use rocket::response::Responder;
use rocket::serde::Serialize;
use rocket::Request;
use rocket_okapi::okapi::openapi3::Responses;
use rocket_okapi::r#gen::OpenApiGenerator;
use rocket_okapi::request::{OpenApiFromRequest, RequestHeaderInput};
use rocket_okapi::response::OpenApiResponderInner;
use serde_json::Value;
use std::collections::HashMap;
use Common::Helper::Functions::to_static_str;
use Common::User::UserAuthManager::UserAuthManager;
use Infrastructure::MainSetup::MainConfigFactory;

#[derive(Responder, Debug)]
pub enum NetworkResponse {
    #[response(status = 201)]
    Created(String),
    #[response(status = 400)]
    BadRequest(String),
    #[response(status = 401)]
    Unauthorized(String),
    #[response(status = 404)]
    NotFound(String),
    #[response(status = 407)]
    ProxyRequired(String),
    #[response(status = 409)]
    Conflict(String),
}

impl OpenApiResponderInner for NetworkResponse {
    fn responses(_gen: &mut OpenApiGenerator) -> rocket_okapi::Result<Responses> {
        Ok(Responses::default())
    }
}

#[derive(Serialize)]
pub enum ResponseBody {
    Message(String),
    //AuthToken(String),
}

#[derive(Serialize)]
#[serde(crate = "rocket::serde")]
pub struct Response {
    pub body: ResponseBody,
}

#[derive(Debug)]
pub struct JwToken<'r>(pub &'r str);

impl<'r> OpenApiFromRequest<'r> for JwToken<'r> {
    fn from_request_input(
        _gen: &mut rocket_okapi::r#gen::OpenApiGenerator,
        _name: String,
        _required: bool,
    ) -> rocket_okapi::Result<rocket_okapi::request::RequestHeaderInput> {
        Ok(RequestHeaderInput::None)
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for JwToken<'r> {
    type Error = NetworkResponse;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, NetworkResponse> {
        fn is_valid(
            key: &str,
        ) -> Result<TokenData<HashMap<String, Value>>, jsonwebtoken::errors::Error> {
            let mainConfig = MainConfigFactory::getConfig();
            let jwtResult = UserAuthManager::decoder(
                key,
                &mainConfig.oiaudienceid,
                &JwTokenFactory::GetOiPublicKey(),
            );
            if let Ok(jwt) = jwtResult.as_ref() {
                if JwTokenFactory::HasValidUserGroup(jwt, &mainConfig.oiusergroupkeys) {
                    return Ok(jwt.clone());
                } else {
                    let params: Vec<&str> = mainConfig.oiuserkeys.split(';').collect();
                    let user = jwt.claims[params[1]].as_str().unwrap();
                    Common::Logging::Logger::Log::Dump(
                        "Group validation for user failed: {}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Error,
                        &[&format!("\x1b[31m{}\x1b[0m", user,)],
                    );
                    return Err(ErrorKind::MissingRequiredClaim(user.to_string()).into());
                }
            }
            Err(ErrorKind::from(jwtResult.err().unwrap()).into())
        }

        let isExpired = request.cookies().get("session_id").map(|cookie| {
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
            result = request.cookies().get("session_id").map_or(
                Outcome::Forward(Status::Unauthorized),
                |cookie| {
                    let sessionId = cookie.value();
                    let tokenOption = JwTokenFactory::GetToken(sessionId);
                    if let Some(token) = tokenOption {
                        Common::Logging::Logger::Log::Dump(
                            "Session id: {}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[&format!("\x1b[34m{}\x1b[0m", sessionId)],
                        );
                        match is_valid(&token) {
                            Ok(jwt) => {
                                Common::Logging::Logger::Log::Dump(
                                    "Request from user: {}",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Info,
                                    &[&format!(
                                        "\x1b[31m{}\x1b[0m",
                                        jwt.claims["unique_name"].as_str().unwrap(),
                                    )],
                                );
                                return Outcome::Success(JwToken(to_static_str(token)));
                            }
                            Err(err) => match &err.kind() {
                                jsonwebtoken::errors::ErrorKind::ExpiredSignature => {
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
                                "Error for host: {}",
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
