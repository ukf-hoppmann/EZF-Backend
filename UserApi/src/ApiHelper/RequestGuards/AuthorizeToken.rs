/// Authorization guard for Rocket requests that validates user permissions via Keycloak.
///
/// This guard ensures that authenticated users have the necessary permissions to access
/// specific resources based on their group memberships and the requested operation scope
/// (Read, Write, Delete).
///
/// # Fields
///
/// * `user` - Reference to the authenticated token information containing user details and groups
/// * `permission` - Boolean indicating whether the user has permission for the requested resource
///
/// # Authorization Flow
///
/// 1. Verifies that an authentication cookie (SID_TOKEN) exists in the request
/// 2. Validates the user's authentication token via `AuthenticateToken` guard
/// 3. Parses query parameters from the request URI
/// 4. Determines the authorization scope based on HTTP method:
///    - DELETE → Delete scope
///    - POST/PUT/PATCH → Write scope
///    - Others → Read scope
/// 5. Checks permissions against Keycloak's UMA (User-Managed Access) endpoint
///
/// # Permission Checking
///
/// - Resources in the whitelist automatically grant access
/// - For other resources, checks if the user's MV group has permission via Keycloak
/// - Supports template-related and process-related resource blacklists
/// - Encodes claim tokens containing process IDs for fine-grained access control
///
/// # Errors
///
/// Returns `NetworkResponse::Unauthorized` if:
/// - No authentication cookie is present
/// - User authentication fails
/// - Keycloak permission check fails
///
use std::collections::HashMap;
use crate::ApiHelper::Http::{ AUTHORIZATION_BASIC_HEADER, FORM_HEADER };
use crate::ApiHelper::RequestGuards::SID_TOKEN;
use ApplicationConfig::{ MappingKey, find_keys_for_value };
use crate::ApiHelper::ApiError::ApiError;
use ApplicationConfig::MainConfig;
use ApplicationConfig::home_dir;
use base64::{ Engine, engine::general_purpose };
use dyn_fmt::AsStrFormatExt;
use rocket::{ Request, http::Status, request::{ FromRequest, Outcome } };
use rocket_okapi::request::{ OpenApiFromRequest, RequestHeaderInput };
use serde_json::json;
use PluginContracts::ApiContract::{ PluginEndpointRequest, PluginHttpMethod, PluginPrincipal };
use crate::{
    ApiHelper::{
        RequestGuards::{
            AuthError,
            AuthHelper::AuthHelper::build_form_pairs,
            AuthScope,
            AuthorizeList,
            NetworkResponse::NetworkResponse,
            Response,
            ResponseBody,
            post_oi_endpoint,
        },
    },
    RestApi::query::UriQueryKey,
};
use crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken;
use crate::ApiHelper::AppState::AppState;

#[derive(Debug)]
pub struct AuthorizeToken<'r> {
    pub user: &'r AuthenticateToken,
    pub permission: bool,
}

fn get_white_list<'a>(authorization_lists: &'a HashMap<MappingKey, String>) -> Vec<&'a MappingKey> {
    let descriptor = AuthorizeList::WhiteList.to_string();
    let list = find_keys_for_value(authorization_lists, &descriptor);
    list
}

fn get_resource_template_related_list<'a>(
    authorization_lists: &'a HashMap<MappingKey, String>
) -> Vec<&'a MappingKey> {
    let descriptor = AuthorizeList::ResourceTemplateBlackList.to_string();
    let list = find_keys_for_value(authorization_lists, &descriptor);
    list
}

fn get_resource_process_related_list<'a>(
    authorization_lists: &'a HashMap<MappingKey, String>
) -> Vec<&'a MappingKey> {
    let descriptor = AuthorizeList::ResourceProcessRelatedBlackList.to_string();
    let list = find_keys_for_value(authorization_lists, &descriptor);
    list
}

#[derive(serde::Deserialize)]
struct ProcessLookupResult {
    #[serde(rename = "process_id")]
    process_id: Option<String>,
}

async fn get_process_id(
    user_id: &str,
    process_value_id: &str,
    include_inactives: bool
) -> Result<Option<String>, ApiError> {
    let inner_query = format!(
        "template=false&pid={}&includeInactives={}",
        urlencoding::encode(process_value_id),
        include_inactives
    );
    let request = PluginEndpointRequest {
        endpoint_id: "get-process-by-id".to_owned(),
        method: PluginHttpMethod::Get,
        raw_path: "/getProcessById".to_owned(),
        base_path: "/".to_owned(),
        raw_query: Some(format!("query={}", urlencoding::encode(&inner_query))),
        content_type: None,
        body: Vec::new(),
        principal: PluginPrincipal {
            user_id: user_id.to_owned(),
            username: user_id.to_owned(),
            given_name: String::new(),
            family_name: String::new(),
            groups: Vec::new(),
            session_id: String::new(),
        },
    };

    let response = rocket::tokio::task
        ::spawn_blocking(move || { PluginHost::Factory::handle_endpoint(request) }).await
        .map_err(|error| {
            ApiError::new("Failed to load process.", Some(format!("Plugin worker failed: {error}")))
        })?
        .map_err(|error| ApiError::new(error.user_message, error.detailed_message))?;

    if !(200..300).contains(&response.status) {
        return Err(
            ApiError::new(
                "Failed to load process.",
                Some(
                    format!(
                        "HTTP status {}: {}",
                        response.status,
                        String::from_utf8_lossy(&response.body)
                    )
                )
            )
        );
    }

    serde_json
        ::from_slice::<Option<ProcessLookupResult>>(&response.body)
        .map(|process| process.and_then(|value| value.process_id))
        .map_err(|error| {
            ApiError::new("Failed to parse process result.", Some(error.to_string()))
        })
}

async fn get_process_id_from_query(
    resource: &str,
    user_id: &str,
    queries: &HashMap<String, String>,
    authorization_lists: &HashMap<MappingKey, String>
) -> Option<String> {
    let template_key = UriQueryKey::Template.to_string().to_ascii_lowercase();
    let process_id_key = UriQueryKey::PId.to_string().to_ascii_lowercase();
    let binding = get_resource_template_related_list(authorization_lists);
    let found_resource = binding.iter().find(|candidate| resource.eq(&candidate.key));

    let result = if found_resource.is_some() {
        let is_template = queries
            .get(&template_key)
            .is_some_and(|value| value.eq_ignore_ascii_case("true"));
        let id = queries.get(&process_id_key)?.to_string();

        if is_template {
            Ok(Some(id))
        } else {
            get_process_id(user_id, &id, false).await
        }
    } else {
        let binding = get_resource_process_related_list(authorization_lists);
        let found_resource = binding.iter().find(|candidate| resource.eq(&candidate.key));

        if found_resource.is_some() {
            let id = queries.get(&process_id_key)?.to_string();
            Ok(Some(id))
        } else {
            Err(ApiError::new("Resource is not in the process-related black list", None))
        }
    };

    let result = match result {
        Ok(process_id) => process_id.map(|id| id.to_uppercase()),
        Err(_) => None,
    };

    result
}

async fn prepare_resource_claims(
    resource: &str,
    user_id: &str,
    user_group: &str,
    queries: &HashMap<String, String>,
    authorization_lists: &HashMap<MappingKey, String>
) -> Option<(String, String)> {
    let resource_uri = match
        get_resource_template_related_list(authorization_lists)
            .iter()
            .find(|candidate| resource.eq(&candidate.key))
            .copied()
    {
        Some(found_resource) => found_resource.key.clone(),
        None =>
            match
                get_resource_process_related_list(authorization_lists)
                    .iter()
                    .find(|candidate| resource.eq(&candidate.key))
                    .copied()
            {
                Some(found_resource) => found_resource.key.clone(),
                None => {
                    return None;
                }
            }
    };

    let claim_part = resource_uri.strip_prefix('/')?;
    let process_id = get_process_id_from_query(
        resource,
        user_id,
        queries,
        authorization_lists
    ).await?;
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

fn auth_error_response(error: AuthError) -> (Status, NetworkResponse) {
    match error {
        AuthError::Forbidden =>
            (Status::Forbidden, NetworkResponse::Forbidden("Access denied".to_string())),
        AuthError::MissingToken | AuthError::InvalidToken | AuthError::TokenExpired =>
            (
                Status::Unauthorized,
                NetworkResponse::Unauthorized("Authentication failed".to_string()),
            ),
        AuthError::KeycloakError | AuthError::OtherError(_) =>
            (
                Status::PreconditionFailed,
                NetworkResponse::Unauthorized(
                    "Authorization service validation failed".to_string()
                ),
            ),
    }
}

fn resource_path(uri: &str, base_url_extension: Option<&str>) -> String {
    let path = uri
        .split_once('?')
        .map(|(path, _)| path)
        .unwrap_or(uri);
    let normalized_path = path.trim_end_matches('/').to_ascii_lowercase();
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
    config: &MainConfig,
    user: &AuthenticateToken,
    resource: &str,
    queries: &HashMap<String, String>,
    scope: AuthScope
) -> Result<bool, AuthError> {
    let main_config = config;

    if
        get_white_list(&main_config.authorization_lists)
            .iter()
            .any(|endpoint| resource.eq(&endpoint.key.to_ascii_lowercase()))
    {
        return Ok(true);
    }

    let mut path = std::path::PathBuf::from(home_dir());
    path.push(&main_config.deploymentlocation);
    let auth_url = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper
        ::kctokenurl(main_config)
        .to_string();

    for group in &user.groups {
        let Some(user_group) = is_mv_group(group) else {
            continue;
        };
        let resource_claim = prepare_resource_claims(
            resource,
            &user.user_id,
            user_group,
            queries,
            &main_config.authorization_lists
        ).await.ok_or(AuthError::KeycloakError)?;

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
            main_config,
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
        let state = match request.rocket().state::<AppState>() {
            Some(state) => state,
            None => {
                return Outcome::Error((
                    Status::InternalServerError,
                    NetworkResponse::InternalServerError(
                        "Application state is unavailable".to_owned()
                    ),
                ));
            }
        };
        let main_config = state.config();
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
            Outcome::Error((_status, error)) => {
                log::warn!(target: crate::LOGGER_TARGET, "Authentication guard rejected resource {}: {:?}", resource, error);
                let (status, response) = auth_error_response(error);
                return Outcome::Error((status, response));
            }
            Outcome::Forward(status) => {
                return Outcome::Forward(status);
            }
        };

        let queries = parse_query_parameters(&uri);
        let scope = authorization_scope(request.method());
        match check_permission_with_keycloak(main_config, user, &resource, &queries, scope).await {
            Ok(true) => Outcome::Success(AuthorizeToken { user, permission: true }),
            Ok(false) => {
                let user_label = format!(
                    "\x1b[31m{} ({} {})\x1b[0m",
                    user.username,
                    user.given_name,
                    user.family_name
                );
                log::warn!(target: crate::LOGGER_TARGET, "Authorization denied for user {} on resource {}.", user_label, resource);
                Outcome::Error((
                    Status::Forbidden,
                    NetworkResponse::Forbidden("Access denied".to_string()),
                ))
            }
            Err(error) => {
                let user_label = format!(
                    "\x1b[31m{} ({} {})\x1b[0m",
                    user.username,
                    user.given_name,
                    user.family_name
                );
                log::warn!(target: crate::LOGGER_TARGET, "Authorization check failed for user {} on resource {}: {:?}", user_label, resource, error);
                let (status, response) = auth_error_response(error);
                Outcome::Error((status, response))
            }
        }
    }
}
