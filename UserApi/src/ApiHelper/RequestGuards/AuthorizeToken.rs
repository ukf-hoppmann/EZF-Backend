/// `AuthorizeToken` is a Rocket request guard that handles authorization for API endpoints.
///
/// This guard verifies that an authenticated user has the necessary permissions to access
/// a requested resource by validating their credentials against a Keycloak authorization server.
///
/// # Fields
///
/// * `user` - Reference to the authenticated user token information
/// * `permission` - Boolean flag indicating whether the user has permission to access the resource
///
/// # Implementation Details
///
/// The guard performs the following checks:
/// 1. Verifies the presence of an authentication cookie (SID_TOKEN)
/// 2. Validates the user's identity through `AuthenticateToken`
/// 3. Extracts the requested resource path and query parameters from the request URI
/// 4. Checks if the resource is whitelisted (bypasses Keycloak authorization)
/// 5. For non-whitelisted resources, verifies permissions with Keycloak using UMA (User-Managed Access) protocol
/// 6. Processes user group information and constructs resource claims for authorization
///
/// # Resource Whitelist
///
/// Resources in `RESOURCE_WHITE_LIST` are automatically granted access without Keycloak verification.
/// These include public endpoints like `/version`, `/getLogoutUrl`, and various read operations.
///
/// # Authorization Flow
///
/// For protected resources, the guard:
/// - Extracts the process ID from query parameters
/// - Builds a JWT claim token containing the process ID and user group
/// - Sends a UMA decision request to Keycloak with Basic authentication
/// - Returns permission status based on Keycloak's response
///
/// # Errors
///
/// Returns `NetworkResponse::Unauthorized` if:
/// - No authentication cookie is detected
/// - User authentication fails
/// - Keycloak authorization check fails
/// - User does not belong to required MV group structure
use std::collections::HashMap;
use Common::{
    Database::UriQueryKey,
    Helper::Functions::getHomeDir,
    Net::BlockingSecureHttp::{ AUTHORIZATION_BASIC_HEADER, FORM_HEADER },
    User::SID_TOKEN,
};
use Entities::Data::ProcessCore::Process;
use Infrastructure::MainSetup::MainConfigFactory;
use base64::{ Engine, engine::general_purpose };
use dyn_fmt::AsStrFormatExt;
use regex::Regex;
use rocket::{ Request, http::Status, request::{ FromRequest, Outcome } };
#[cfg(feature = "login_required")]
use rocket_okapi::request::{ OpenApiFromRequest, RequestHeaderInput };
use serde_json::json;
use crate::ApiHelper::{
    ApiCalls::processGetProcessById,
    RequestGuards::{
        AuthError,
        AuthHelper::AuthHelper::build_form_pairs,
        AuthScope,
        NetworkResponse::NetworkResponse,
        Response,
        ResponseBody,
        post_oi_endpoint,
    },
};
use crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken;

#[derive(Debug)]
pub struct AuthorizeToken<'r> {
    pub user: &'r AuthenticateToken,
    pub permission: bool,
}

const RESOURCE_BLACK_LIST: &[&'static str] = &["/getFormById"];

const RESOURCE_WHITE_LIST: &[&'static str] = &[
    "/version",
    "/getLogoutUrl",
    "/getlogout",
    "/getTableRowCount",
    "/getPatientList",
    "/getProcessListById",
    "/getProcessById",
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

fn get_process_id_from_query(user_id: &str, queries: &HashMap<&str, &str>) -> Option<String> {
    let template = queries
        .get(UriQueryKey::Template.to_string().to_lowercase().as_str())?
        .to_string();

    let is_template = if template.to_lowercase().eq("true") { true } else { false };
    let id = queries.get(UriQueryKey::PId.to_string().to_lowercase().as_str())?.to_string();

    let result = if is_template {
        Ok(Process { process_id: Some(id), ..Default::default() })
    } else {
        processGetProcessById(user_id, &id, false)
    };

    let returnData = match result {
        Ok(data) => data.process_id.map(|id| { id.to_uppercase() }),
        Err(_) => None,
    };

    returnData
}

fn prepare_resource_claims(
    resource: &str,
    user_id: &str,
    user_group: &str,
    queries: &HashMap<&str, &str>
) -> Option<(String, String)> {
    let resource_uri = RESOURCE_BLACK_LIST.into_iter()
        .filter(|&&whitelisted| { resource.contains(&whitelisted.to_lowercase()) })
        .collect::<Vec<_>>()
        .first()?
        .to_string();

    let claim_part = resource_uri.split_once('/').map(|(_, post_part)| post_part)?;
    let process_id = get_process_id_from_query(user_id, queries)?;
    let claim_json =
        json!({format!("claim-{}-{}", claim_part, user_group).to_lowercase().as_str(): [&process_id]});
    let result = if !claim_json.is_null() {
        let claim_token = general_purpose::STANDARD.encode(claim_json.to_string());
        Some((format!("{}-{}", resource_uri, user_group).to_lowercase(), claim_token))
    } else {
        None
    };

    result
}

fn is_mv_group(group: &str) -> Option<&str> {
    let user_group = match group.split_once('/') {
        Some((root, sub_group)) => if
            root.to_lowercase().eq(&super::UserGroup::MV.to_string().to_lowercase())
        {
            Some(sub_group)
        } else {
            None
        }
        None => None,
    };
    user_group
}

async fn check_permission_with_keycloak<'r>(
    user: &AuthenticateToken,
    resource: &str,
    queries: &HashMap<&str, &str>,
    scope: AuthScope
) -> Result<bool, AuthError> {
    let main_config = MainConfigFactory::getConfig();
    let ref auth_url = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper
        ::kctokenurl()
        .to_string();

    let found = RESOURCE_WHITE_LIST.iter().any(|&whitelisted| {
        resource.contains(&whitelisted.to_lowercase())
    });

    let result: Result<bool, AuthError> = if !found {
        let mut decisions_ok: Result<bool, AuthError> = Ok(false);
        let ref mut path = std::path::PathBuf::from(getHomeDir());
        path.push(main_config.deploymentlocation);

        for group in &user.groups {
            let user_group = match is_mv_group(group) {
                Some(sub_group) => sub_group,
                None => {
                    return Ok(false);
                }
            };

            let resource_claim = prepare_resource_claims(
                resource,
                &user.user_id,
                user_group,
                queries
            ).ok_or(AuthError::KeycloakError)?;

            let keycloak_resource = match scope {
                AuthScope::Read => format!("{}#read", resource_claim.0),
                AuthScope::Write => format!("{}#write", resource_claim.0),
                AuthScope::Delete => format!("{}#delete", resource_claim.0),
            };

            let params = [
                ("grant_type", "urn:ietf:params:oauth:grant-type:uma-ticket"),
                ("audience", &main_config.oiclientid),
                ("response_mode", "decision"),
                ("permission_resource_format", "uri"),
                ("permission", &keycloak_resource),
                ("permission_resource_matching_uri", "true"),
            ];

            let mut url_encoded_data = build_form_pairs(&params);

            let params = [
                ("claim_token_format", "urn:ietf:params:oauth:token-type:jwt"),
                ("claim_token", &resource_claim.1),
            ];

            let mut appended_url_encoded_data = build_form_pairs(&params);
            url_encoded_data.append(&mut appended_url_encoded_data);

            let authosization_basic = general_purpose::STANDARD.encode(
                &format!("{}:{}", main_config.oiclientid, main_config.oiclientsecret)
            );

            let decisioon = post_oi_endpoint::<super::AuthHelper::AuthHelper::UmaDecisionResponse>(
                path,
                &url_encoded_data,
                FORM_HEADER,
                &AUTHORIZATION_BASIC_HEADER.format(&[&authosization_basic]),
                "",
                &auth_url
            ).await;

            let descision = match decisioon {
                Some(dec) => Some(dec.result),
                None => Some(false),
            };

            if !descision.as_ref().unwrap() {
                continue;
            }

            decisions_ok = Ok(true);
            break;
        }
        decisions_ok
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

        let has_cookie = request.cookies().get(SID_TOKEN).is_some();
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

            let params = request
                .query_fields()
                .map(|f| { f.value.to_string() })
                .collect::<Vec<String>>();

            let has_values = params.iter().any(|s| !s.is_empty());
            let queries = if has_values {
                let q = params
                    .iter()
                    .flat_map(|s| {
                        let s = s.split('&');
                        s.map(|d| {
                            let l = d.split_once('=');
                            l.unwrap()
                        })
                    })
                    .collect::<HashMap<&str, &str>>();
                q
            } else {
                HashMap::default()
            };

            match check_permission_with_keycloak(user, &resource, &queries, AuthScope::Read).await {
                Ok(permission) => Outcome::Success(AuthorizeToken { user, permission }),
                Err(e) =>
                    Outcome::Error((
                        Status::PreconditionFailed,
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
