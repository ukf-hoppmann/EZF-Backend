/// Request guard that validates the user session from the private `KC_TOKEN` cookie.
///
/// This guard performs authentication and user extraction for protected Rocket routes:
///
/// 1. Reads the private `KC_TOKEN` cookie from the incoming request.
/// 2. Resolves the token pair via `AuthenticateTokenFactory::GetToken`.
/// 3. Decodes and verifies the JWT using OpenID public key material.
/// 4. Extracts user identity fields (`userident`, LDAP token, username, first name, last name).
/// 5. Returns `Outcome::Success(AuthenticateToken(...))` on success.
///
/// # Returned Tuple Contents
///
/// `AuthenticateToken<'r>` wraps:
/// - `0`: user identifier
/// - `1`: LDAP token
/// - `2`: username (derived from identifier prefix before `,`)
/// - `3`: first name
/// - `4`: last name
///
/// # Failure Behavior
///
/// - Missing cookie → `401 Unauthorized` (`"Session expired"`).
/// - Expired/invalid JWT → logs out cookie session and returns `401 Unauthorized`.
/// - Other JWT validation failures → logs out and returns `401 Unauthorized` with error detail.
/// - Missing token mapping (e.g., backend/session source unavailable) →
///   `407 Proxy Authentication Required` with host-related diagnostic.
///
/// # OpenAPI
///
/// When the `login_required` feature is enabled, this guard contributes no explicit
/// request header schema (`RequestHeaderInput::None`), because auth is cookie-based.
///
/// # Notes
///
/// - The guard performs side effects on auth failures by invoking `AuthenticateTokenFactory::Logout`.
/// - User-visible error payloads are serialized into `NetworkResponse`.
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
        let has_cookie = request.cookies().get_private(KC_TOKEN).is_some();
        if has_cookie {
            result = request
                .cookies()
                .get_private(KC_TOKEN)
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
