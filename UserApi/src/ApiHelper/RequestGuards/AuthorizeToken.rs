use Common::{
    Helper::Functions::getHomeDir,
    Net::SecureHttp::{ AUTHORIZATION_BASIC_HEADER, FORM_HEADER },
    User::KC_TOKEN,
};
use Infrastructure::MainSetup::MainConfigFactory;
use base64::{ Engine, engine::general_purpose };
use dyn_fmt::AsStrFormatExt;
use regex::Regex;
use rocket::{ Request, http::Status, request::{ FromRequest, Outcome } };
#[cfg(feature = "login_required")]
use rocket_okapi::request::{ OpenApiFromRequest, RequestHeaderInput };
use serde_json::json;
use crate::ApiHelper::RequestGuards::{
    AuthError,
    AuthScope,
    NetworkResponse::NetworkResponse,
    Response,
    ResponseBody,
    post_oi_endpoint,
};
use crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken;

#[derive(Debug)]
pub struct AuthorizeToken<'r> {
    pub user: &'r AuthenticateToken,
}

const RESOURCE_WHITE_LIST: &[&'static str] = &[
    "/version",
    "/getLogoutUrl",
    "/getlogout",
    "/getTableRowCount",
    "/getProcessListById",
    "/getProcessById",
    "/getFormById",
    "/getRecursiveFormById",
    "/getFieldExtension",
    "/getViewByProcessIdRowCount",
    "/getViewByProcessId",
    "/persistLogFromUi",
    "/persistProcessTemplate",
    "/persistProcessForm",
    "/persistRecursiveProcessForm",
    "/persistPatient",
];

fn prepare_resource_claims(user: &AuthenticateToken) -> Option<String> {
    let claim_json =
        json!({"claim-user-ids": [general_purpose::STANDARD.encode(&user.user_id)]
        });

    if !claim_json.is_null() {
        let claim_token = general_purpose::STANDARD.encode(claim_json.to_string());
        return Some(claim_token);
    }

    None
}

async fn check_permission_with_keycloak<'r>(
    user: &AuthenticateToken,
    resource: &str,
    scope: AuthScope
) -> Result<bool, AuthError> {
    let main_config = MainConfigFactory::getConfig();
    let ref auth_url = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper
        ::kctokenurl()
        .to_string();

    let found = RESOURCE_WHITE_LIST.iter().any(|&whitelisted| {
        resource.contains(&whitelisted.to_lowercase())
    });

    let result = if !found {
        let resource = match scope {
            AuthScope::Read => format!("{}#read", resource),
            AuthScope::Write => format!("{}#write", resource),
            AuthScope::Delete => format!("{}#delete", resource),
        };

        let params = [
            ("grant_type", "urn:ietf:params:oauth:grant-type:uma-ticket"),
            ("audience", &main_config.oiclientid),
            ("response_mode", "decision"),
            ("permission_resource_format", "uri"),
            ("permission", &resource),
            ("permission_resource_matching_uri", "true"),
        ];

        let form_body = format!(
            "grant_type={}&audience={}&response_mode={}&permission_resource_format={}&permission={}&permission_resource_matching_uri={}",
            params[0].1,
            params[1].1,
            params[2].1,
            params[3].1,
            params[4].1,
            params[5].1
        );

        let mut url_encoded_data = form_body
            .split('&')
            .map(|s| s.to_string())
            .collect::<Vec<String>>();

        let claims_option = prepare_resource_claims(user);
        if let Some(claims) = claims_option.as_ref() {
            url_encoded_data.push(
                format!("claim_token_format=urn:ietf:params:oauth:token-type:jwt")
            );
            url_encoded_data.push(format!("claim_token={}", claims));
        }

        let ref mut path = std::path::PathBuf::from(getHomeDir());
        path.push(main_config.deploymentlocation);

        let authosization_basic = general_purpose::STANDARD.encode(
            &format!("{}:{}", main_config.oiclientid, main_config.oiclientsecret)
        );

        let decisioon = post_oi_endpoint::<super::AuthHelper::AuthHelper::UmaDecisionResponse>(
            path,
            url_encoded_data,
            FORM_HEADER,
            &AUTHORIZATION_BASIC_HEADER.format(&[&authosization_basic]),
            "",
            &auth_url
        ).await;

        match decisioon {
            Some(dec) => Ok(dec.result),
            None => Err(AuthError::KeycloakError),
        }
    } else {
        Ok(true)
    };

    result
}

#[cfg(feature = "login_required")]
impl<'r> OpenApiFromRequest<'r> for AuthorizeToken<'r> {
    fn from_request_input(
        _gen: &mut rocket_okapi::r#gen::OpenApiGenerator,
        _name: String,
        _required: bool
    ) -> rocket_okapi::Result<rocket_okapi::request::RequestHeaderInput> {
        Ok(RequestHeaderInput::None)
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for AuthorizeToken<'r> {
    type Error = NetworkResponse;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let result;
        let main_config = MainConfigFactory::getConfig();

        let pattern = format!(
            r"^{}(/[^?]+)(?:\?.*)?$",
            regex::escape(&main_config.baseUrlExtension.unwrap_or_default())
        );
        let re = Regex::new(&pattern).unwrap();

        let uri_str = request.uri().to_string();
        let resource = match re.captures(&uri_str) {
            Some(caps) => caps.get(1).unwrap().as_str().to_lowercase(),
            None => uri_str.to_lowercase(),
        };

        println!("Resource: {:?}", resource);

        let has_cookie = request.cookies().get(KC_TOKEN).is_some();
        result = if has_cookie {
            let user = match request.guard::<&AuthenticateToken>().await {
                Outcome::Success(user) => user,
                Outcome::Error((status, err)) => {
                    return Outcome::Error((
                        status,
                        NetworkResponse::Unauthorized(format!("{:?}", err)),
                    ));
                }
                Outcome::Forward(status) => {
                    return Outcome::Forward(status);
                }
            };

            match check_permission_with_keycloak(user, &resource, AuthScope::Read).await {
                Ok(true) => Outcome::Success(AuthorizeToken { user }),
                Ok(false) => {
                    let response = Response {
                        body: ResponseBody::Message(
                            format!(
                                "No permission for user {} on endpoint {}",
                                user.username,
                                resource
                            )
                        ),
                    };
                    let outcome = Outcome::Error((
                        Status::Forbidden,
                        NetworkResponse::Unauthorized(serde_json::to_string(&response).unwrap()),
                    ));
                    outcome
                }
                Err(e) =>
                    Outcome::Error((
                        Status::InternalServerError,
                        NetworkResponse::Unauthorized(format!("{:?}", e)),
                    )),
            }
        } else {
            let response = Response {
                body: ResponseBody::Message(format!("No cookie detected - {}", resource)),
            };

            let result = Outcome::Error((
                Status::Unauthorized,
                NetworkResponse::Unauthorized(serde_json::to_string(&response).unwrap()),
            ));
            result
        };

        result
    }
}
