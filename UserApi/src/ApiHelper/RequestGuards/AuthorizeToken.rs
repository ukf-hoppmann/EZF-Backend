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
    Net::{ AUTHORIZATION_BASIC_HEADER, FORM_HEADER },
    User::SID_TOKEN,
};
use Entities::Data::ProcessCore::Process;
use Infrastructure::MainSetup::MainConfigFactory;
use base64::{ Engine, engine::general_purpose };
use dyn_fmt::AsStrFormatExt;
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

const RESOURCE_TEMPLATE_RELATED_BLACK_LIST: &[&str] = &["/getformbyid"];

const RESOURCE_PROCESS_RELATED_BLACK_LIST: &[&str] = &[
    "/getviewbyprocessidrowcount",
    "/getviewbyprocessid",
];

const RESOURCE_WHITE_LIST: &[&str] = &[
    "/version",
    "/getlogouturl",
    "/getlogout",
    "/gettablerowcount",
    "/getpatientlist",
    "/getprocesslistbyid",
    "/getprocessbyid",
    "/getrecursiveformbyid",
    "/getfieldextension",
    "/persistlogfromui",
    "/persistprocesstemplate",
    "/persistprocessform",
    "/persistrecursiveprocessform",
    "/persistpatient",
];

fn get_process_id_from_query(
    resource: &str,
    user_id: &str,
    queries: &HashMap<String, String>
) -> Option<String> {
    let template_key = UriQueryKey::Template.to_string().to_ascii_lowercase();
    let process_id_key = UriQueryKey::PId.to_string().to_ascii_lowercase();
    let found_resource = RESOURCE_TEMPLATE_RELATED_BLACK_LIST.iter().find(|candidate|
        resource.eq(**candidate)
    );

    let result = if found_resource.is_some() {
        let is_template = queries
            .get(&template_key)
            .is_some_and(|value| value.eq_ignore_ascii_case("true"));
        let id = queries.get(&process_id_key)?.to_string();

        let result = if is_template {
            Ok(Process { process_id: Some(id.clone()), ..Default::default() })
        } else {
            processGetProcessById(user_id, &id, false)
        };
        result
    } else {
        let found_resource = RESOURCE_PROCESS_RELATED_BLACK_LIST.iter().find(|candidate|
            resource.eq(**candidate)
        );
        if found_resource.is_some() {
            let id = queries.get(&process_id_key)?.to_string();
            Ok(Process { process_id: Some(id.clone()), ..Default::default() })
        } else {
            Err(
                Entities::Data::Error::ErrorData::new(
                    "Resource is not in the process-related black list",
                    None
                )
            )
        }
    };

    let result = match result {
        Ok(data) => data.process_id.map(|id| id.to_uppercase()),
        Err(_) => None,
    };
    result
}

fn prepare_resource_claims(
    resource: &str,
    user_id: &str,
    user_group: &str,
    queries: &HashMap<String, String>
) -> Option<(String, String)> {
    let resource_uri = match
        RESOURCE_TEMPLATE_RELATED_BLACK_LIST.iter()
            .find(|candidate| resource.eq(**candidate))
            .copied()
    {
        Some(res) => res.to_string(),
        None =>
            match
                RESOURCE_PROCESS_RELATED_BLACK_LIST.iter()
                    .find(|candidate| resource.eq(**candidate))
                    .copied()
            {
                Some(res) => res.to_string(),
                None => {
                    return None;
                }
            }
    };

    let claim_part = resource_uri.strip_prefix('/')?;
    let process_id = get_process_id_from_query(resource, user_id, queries)?;
    let claim_name = format!("claim-{claim_part}-{user_group}").to_lowercase();
    let claim_json = json!({ claim_name: [process_id] });
    let claim_token = general_purpose::STANDARD.encode(claim_json.to_string());

    Some((format!("{resource_uri}-{user_group}").to_lowercase(), claim_token))
}

fn decode_query_component(value: &str) -> String {
    urlencoding
        ::decode(value)
        .map(|decoded| decoded.into_owned())
        .unwrap_or_else(|_| value.to_string())
}

fn insert_query_pair(queries: &mut HashMap<String, String>, key: &str, value: &str) {
    let key = decode_query_component(key).trim().to_ascii_lowercase();
    if key.is_empty() {
        return;
    }

    queries.insert(key, decode_query_component(value));
}

fn parse_query_parameters(uri: &str) -> HashMap<String, String> {
    let mut queries = HashMap::new();
    let Some((_, raw_query)) = uri.split_once('?') else {
        return queries;
    };

    for outer_part in raw_query.split('&').filter(|part| !part.is_empty()) {
        let Some((outer_key, outer_value)) = outer_part.split_once('=') else {
            continue;
        };
        insert_query_pair(&mut queries, outer_key, outer_value);

        // Several legacy endpoints wrap their actual query in a single encoded
        // `query` parameter. Parse that form as well without assuming it is present.
        let decoded_value = decode_query_component(outer_value);
        for nested_part in decoded_value.split('&').filter(|part| !part.is_empty()) {
            if let Some((nested_key, nested_value)) = nested_part.split_once('=') {
                insert_query_pair(&mut queries, nested_key, nested_value);
            }
        }
    }

    queries
}

fn authorization_scope(method: rocket::http::Method) -> AuthScope {
    match method {
        rocket::http::Method::Delete => AuthScope::Delete,
        rocket::http::Method::Post | rocket::http::Method::Put | rocket::http::Method::Patch =>
            AuthScope::Write,
        _ => AuthScope::Read,
    }
}

fn resource_path(uri: &str, base_url_extension: Option<&str>) -> String {
    let path = uri
        .split_once('?')
        .map(|(path, _)| path)
        .unwrap_or(uri);
    let normalized_path = path.to_ascii_lowercase();
    let base = base_url_extension
        .unwrap_or_default()
        .trim()
        .trim_end_matches('/')
        .to_ascii_lowercase();

    if base.is_empty() || base == "/" {
        return normalized_path;
    }

    normalized_path
        .strip_prefix(&base)
        .filter(|resource| resource.starts_with('/'))
        .unwrap_or(&normalized_path)
        .to_string()
}

fn is_mv_group(group: &str) -> Option<&str> {
    let (root, sub_group) = group.trim_start_matches('/').split_once('/')?;
    root.eq_ignore_ascii_case("MV").then_some(sub_group)
}

async fn check_permission_with_keycloak(
    user: &AuthenticateToken,
    resource: &str,
    queries: &HashMap<String, String>,
    scope: AuthScope
) -> Result<bool, AuthError> {
    let main_config = MainConfigFactory::get_config();

    if RESOURCE_WHITE_LIST.iter().any(|allowed| resource.eq(*allowed)) {
        return Ok(true);
    }

    let mut path = std::path::PathBuf::from(getHomeDir());
    path.push(&main_config.deploymentlocation);
    let auth_url = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper
        ::kctokenurl()
        .to_string();

    for group in &user.groups {
        let Some(user_group) = is_mv_group(group) else {
            continue;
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
            ("audience", main_config.oiclientid.as_str()),
            ("response_mode", "decision"),
            ("permission_resource_format", "uri"),
            ("permission", keycloak_resource.as_str()),
            ("permission_resource_matching_uri", "true"),
        ];
        let mut url_encoded_data = build_form_pairs(&params);
        url_encoded_data.extend(
            build_form_pairs(
                &[
                    ("claim_token_format", "urn:ietf:params:oauth:token-type:jwt"),
                    ("claim_token", resource_claim.1.as_str()),
                ]
            )
        );

        let authorization_basic = general_purpose::STANDARD.encode(
            format!("{}:{}", main_config.oiclientid, main_config.oiclientsecret)
        );
        let decision = post_oi_endpoint::<super::AuthHelper::AuthHelper::UmaDecisionResponse>(
            &path,
            &url_encoded_data,
            FORM_HEADER,
            &AUTHORIZATION_BASIC_HEADER.format(&[&authorization_basic]),
            "",
            &auth_url
        ).await;

        if decision.map(|value| value.result).unwrap_or(false) {
            return Ok(true);
        }
    }

    Ok(false)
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
        let main_config = MainConfigFactory::get_config();
        let uri = request.uri().to_string();
        let resource = resource_path(&uri, main_config.baseUrlExtension.as_deref());

        if request.cookies().get(SID_TOKEN).is_none() {
            let response = Response {
                body: ResponseBody::Message(format!("No cookie detected - {resource}")),
            };
            let message = serde_json
                ::to_string(&response)
                .unwrap_or_else(|_| "No authentication cookie detected".to_string());
            return Outcome::Error((Status::Unauthorized, NetworkResponse::Unauthorized(message)));
        }

        let user = match request.guard::<&AuthenticateToken>().await {
            Outcome::Success(user) => user,
            Outcome::Error((status, error)) => {
                return Outcome::Error((
                    status,
                    NetworkResponse::Unauthorized(format!("{error:?}")),
                ));
            }
            Outcome::Forward(status) => {
                return Outcome::Forward(status);
            }
        };

        let queries = parse_query_parameters(&uri);
        let scope = authorization_scope(request.method());
        match check_permission_with_keycloak(user, &resource, &queries, scope).await {
            Ok(permission) => Outcome::Success(AuthorizeToken { user, permission }),
            Err(error) =>
                Outcome::Error((
                    Status::PreconditionFailed,
                    NetworkResponse::Unauthorized(format!("{error:?}")),
                )),
        }
    }
}
