use crate::ApiHelper::RequestGuards::JwTokenManager::JwTokenFactory;
use crate::ApiHelper::RequestGuards::UserAuthorization::UserAuthorization;
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::TokenData;
use rocket::http::{CookieJar, Status};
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
            let decodedResult = UserAuthorization::decoder(&String::from(key));
            if let Ok(token) = decodedResult {
                return Ok(token);
            }
            Err(ErrorKind::from(decodedResult.err().unwrap()).into())
        }
        let cookies = request
            .guard::<&CookieJar<'_>>()
            .await
            .expect("request cookies");

        for c in cookies.iter() {
            println!("GKO cookie: {:?}", c);
        }

        if let Some(cookie) = cookies.get_private("sessionId") {
            let sessionId = cookie.value();
            let tokenOption = JwTokenFactory::GetToken(sessionId);
            if let Some(token) = tokenOption {
                match is_valid(&token) {
                    Ok(_token) => {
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
            //     match is_valid(key) {
            //         Ok(token) => {
            //             let sessionId = token.claims["sid"].as_str();
            //             if let Some(cookie) = cookies.get("ezJWToken") {
            //                 if cookie.value().eq(sessionId.unwrap()) {
            //                     return Outcome::Success(JwToken(key));
            //                 }
            //             }

            //             return Outcome::Error((
            //                 Status::Unauthorized,
            //                 NetworkResponse::Unauthorized(serde_json::to_string(&sessionId).unwrap()),
            //             ));
            //         }
            //         Err(err) => match &err.kind() {
            //             jsonwebtoken::errors::ErrorKind::ExpiredSignature => {
            //                 let response = Response {
            //                     body: ResponseBody::Message(format!(
            //                         "Error validating JWT token - Expired Token"
            //                     )),
            //                 };
            //                 return Outcome::Error((
            //                     Status::Unauthorized,
            //                     NetworkResponse::Unauthorized(
            //                         serde_json::to_string(&response).unwrap(),
            //                     ),
            //                 ));
            //             }
            //             jsonwebtoken::errors::ErrorKind::InvalidToken => {
            //                 let response = Response {
            //                     body: ResponseBody::Message(format!(
            //                         "Error validating JWT token - Invalid Token"
            //                     )),
            //                 };
            //                 return Outcome::Error((
            //                     Status::Unauthorized,
            //                     NetworkResponse::Unauthorized(
            //                         serde_json::to_string(&response).unwrap(),
            //                     ),
            //                 ));
            //             }
            //             _ => {
            //                 let response = Response {
            //                     body: ResponseBody::Message(format!(
            //                         "Error validating JWT token - {}",
            //                         err
            //                     )),
            //                 };
            //                 return Outcome::Error((
            //                     Status::Unauthorized,
            //                     NetworkResponse::Unauthorized(
            //                         serde_json::to_string(&response).unwrap(),
            //                     ),
            //                 ));
            //             }
            //         },
            //     }
            // }
        }
        Outcome::Error((
            Status::Unauthorized,
            NetworkResponse::Unauthorized(
                serde_json::to_string(&request.host().unwrap().domain().to_string()).unwrap(),
            ),
        ))
    }
}
