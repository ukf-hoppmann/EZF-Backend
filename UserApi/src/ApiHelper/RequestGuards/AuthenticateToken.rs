/// JWT Token extractor for Rocket request guards.
///
/// This struct implements the `FromRequest` trait to automatically extract and validate
/// JWT tokens from incoming HTTP requests. It performs the following operations:
///
/// - Checks for the presence of a `kc_token` cookie in the request
/// - Decodes and validates the JWT token using the configured OpenID Connect public key
/// - Extracts user identification, username, and full name information from the token claims
/// - Handles token expiration and validation errors with appropriate HTTP responses
///
/// # Type Parameters
///
/// * `'r` - Lifetime reference to the request
///
/// # Fields
///
/// The tuple contains:
/// - User identifier (e.g., "uid=username,ou=people,dc=example,dc=com")
/// - JWT token string
/// - Username extracted from the identifier
/// - First name from token claims
/// - Last name from token claims
///
/// # Errors
///
/// Returns `NetworkResponse` errors in the following cases:
/// - `Unauthorized`: Missing session cookie, expired token, or invalid token signature
/// - `ProxyAuthenticationRequired`: Database connection or authentication service unavailable
///
/// # OpenAPI Support
///
/// Implements `OpenApiFromRequest` to support Rocket OpenAPI documentation generation.
/// Currently returns `RequestHeaderInput::None` for schema purposes.
///
/// # Feature Gate
///
/// This implementation is only active when the `login_required` feature is enabled.
use crate::ApiHelper::RequestGuards::NetworkResponse::NetworkResponse;
use Common::User::KC_TOKEN;
use Common::User::UserAuthManager::UserAuthManager;
use Infrastructure::MainSetup::MainConfigFactory;
use jsonwebtoken::TokenData;
use jsonwebtoken::errors::ErrorKind;
use rocket::http::Status;
use rocket::request::{ FromRequest, Outcome };
use rocket::serde::Serialize;
use rocket::Request;
use rocket_okapi::request::{ OpenApiFromRequest, RequestHeaderInput };
use Common::Helper::Functions::to_static_str;
use serde_json::Value;
use std::collections::HashMap;
use crate::ApiHelper::RequestGuards::AuthenticateManager::AuthenticateTokenFactory;

#[derive(Serialize)]
pub enum ResponseBody {
    Message(String),
}

#[derive(Serialize)]
#[serde(crate = "rocket::serde")]
pub struct Response {
    pub body: ResponseBody,
}

#[derive(Debug)]
pub struct AuthenticateToken<'r>(pub (&'r str, &'r str, &'r str, &'r str, &'r str));

#[cfg(feature = "login_required")]
impl<'r> OpenApiFromRequest<'r> for AuthenticateToken<'r> {
    fn from_request_input(
        _gen: &mut rocket_okapi::r#gen::OpenApiGenerator,
        _name: String,
        _required: bool
    ) -> rocket_okapi::Result<rocket_okapi::request::RequestHeaderInput> {
        Ok(RequestHeaderInput::None)
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for AuthenticateToken<'r> {
    type Error = NetworkResponse;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, NetworkResponse> {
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

        let result;
        let main_config = MainConfigFactory::getConfig();
        let has_cookie = request.cookies().get(KC_TOKEN).is_some();
        if has_cookie {
            result = request
                .cookies()
                .get(KC_TOKEN)
                .map_or(Outcome::Forward(Status::Unauthorized), |cookie| {
                    let cookieValue = cookie.value().to_string();
                    let cookieItems = cookieValue.split(';').collect::<Vec<_>>(); // nth(0).unwrap_or_default();
                    let kc_token = *cookieItems.last().unwrap_or(&"");

                    let result = AuthenticateTokenFactory::GetToken(kc_token);
                    if let Some((resource, ldap_token)) = result.as_ref() {
                        match get_decoded_tokens(ldap_token, resource) {
                            Ok(jwt) => {
                                let userident = AuthenticateTokenFactory::GetUserIdentifier(
                                    &jwt,
                                    &main_config.oiuserkeys
                                );

                                let username = userident.split_once(',').unwrap().0.to_string();
                                let firstlastName =
                                    AuthenticateTokenFactory::CreateUserFirstLastName(
                                        &jwt,
                                        &main_config.oiuserkeys
                                    );

                                Common::Logging::Logger::Log::Dump(
                                    "Validation of user {} successfully done.",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Debug,
                                    &[&format!("\x1b[31m{}\x1b[0m", &username)]
                                );

                                return Outcome::Success(
                                    AuthenticateToken((
                                        to_static_str(userident),
                                        to_static_str(ldap_token.clone()),
                                        to_static_str(username),
                                        firstlastName.0,
                                        firstlastName.1,
                                    ))
                                );
                            }
                            Err(err) =>
                                match &err.kind() {
                                    jsonwebtoken::errors::ErrorKind::ExpiredSignature => {
                                        AuthenticateTokenFactory::Logout(request.cookies());
                                        let response = Response {
                                            body: ResponseBody::Message(
                                                format!(
                                                    "Error validating authentication token - Expired Token"
                                                )
                                            ),
                                        };
                                        return Outcome::Error((
                                            Status::Unauthorized,
                                            NetworkResponse::Unauthorized(
                                                serde_json::to_string(&response).unwrap()
                                            ),
                                        ));
                                    }
                                    jsonwebtoken::errors::ErrorKind::InvalidToken => {
                                        AuthenticateTokenFactory::Logout(request.cookies());
                                        let response = Response {
                                            body: ResponseBody::Message(
                                                format!(
                                                    "Error validating authentication token - Invalid Token"
                                                )
                                            ),
                                        };
                                        return Outcome::Error((
                                            Status::Unauthorized,
                                            NetworkResponse::Unauthorized(
                                                serde_json::to_string(&response).unwrap()
                                            ),
                                        ));
                                    }
                                    _ => {
                                        AuthenticateTokenFactory::Logout(request.cookies());
                                        let response = Response {
                                            body: ResponseBody::Message(
                                                format!("Error validating authentication token - {}", err)
                                            ),
                                        };
                                        return Outcome::Error((
                                            Status::Unauthorized,
                                            NetworkResponse::Unauthorized(
                                                serde_json::to_string(&response).unwrap()
                                            ),
                                        ));
                                    }
                                }
                        }
                    }
                    Outcome::Error((
                        Status::ProxyAuthenticationRequired,
                        NetworkResponse::ProxyRequired(
                            serde_json
                                ::to_string(
                                    &format!(
                                        "Host error: Is the database for {} possibly not running or you're not signed in?",
                                        request.host().unwrap().domain().to_string()
                                    )
                                )
                                .unwrap()
                        ),
                    ))
                });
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
