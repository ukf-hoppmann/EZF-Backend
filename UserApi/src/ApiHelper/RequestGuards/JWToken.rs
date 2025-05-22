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

        // let securityScheme = SecurityScheme {
        //     description: Some(format!("Requires an JWT to access, key is: {}", "token")),
        //     data: SecuritySchemeData::ApiKey {
        //         name: "authorization".to_string(),
        //         location: "header".to_string(),
        //     },
        //     extensions: Object::default(),
        // };

        // let mut securityRequirement = SecurityRequirement::new();
        // securityRequirement.insert("JwtAuthorize".to_string(), Vec::new());
        // Ok(RequestHeaderInput::Security(
        //     "JwtAuthorize".to_string(),
        //     securityScheme,
        //     securityRequirement,
        // ))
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
            if let Ok(jwt) = jwtResult {
                return Ok(jwt);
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
