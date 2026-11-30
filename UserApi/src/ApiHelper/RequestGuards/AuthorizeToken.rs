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
/// - Static resources in the configuration whitelist automatically grant access
/// - Dynamic plugin resources use the authorization policy declared in their endpoint descriptor
/// - For permission-checked resources, checks if the user's MV group has permission via Keycloak
/// - Supports declarative process-scoped and template-scoped endpoint claims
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
use ApplicationConfig::MainConfig;
use ApplicationConfig::home_dir;
use base64::{ Engine, engine::general_purpose };
use dyn_fmt::AsStrFormatExt;
use rocket::{ Request, http::Status, request::{ FromRequest, Outcome } };
use rocket_okapi::request::{ OpenApiFromRequest, RequestHeaderInput };
use serde_json::json;
use PluginContracts::ApiContract::{
    PluginEndpointAuthorization,
    PluginEndpointRequest,
    PluginHttpMethod,
    PluginPrincipal,
};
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
            post_uma_decision_endpoint,
        },
    },
};
use crate::ApiHelper::RequestGuards::AuthenticateToken::{
    AuthenticateToken,
    is_backend_capacity_test_request,
};
use crate::ApiHelper::AppState::AppState;
use crate::ApiHelper::ApiFairings::RequestCorrelation;

#[derive(Debug)]
pub struct AuthorizeToken<'r> {
    pub user: &'r AuthenticateToken,
    pub permission: bool,
    pub request_id: uuid::Uuid,
}

fn get_white_list<'a>(
    authorization_lists: &'a HashMap<MappingKey, String>
) -> Vec<&'a MappingKey> {
    let descriptor = AuthorizeList::WhiteList.to_string();
    find_keys_for_value(authorization_lists, &descriptor)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProcessClaimSource {
    Direct(String),
    ProcessValue(String),
}

/// Determines how a declared endpoint policy obtains the process identifier used in its UMA
/// claim. `TemplateScoped` uses a template ID directly for templates and resolves process-value
/// IDs to their owning process for instances. `ProcessScoped` uses the supplied process ID directly.
fn process_claim_source(
    authorization: PluginEndpointAuthorization,
    queries: &HashMap<String, String>
) -> Option<ProcessClaimSource> {
    let process_id = queries.get("pid")?.trim();
    if process_id.is_empty() {
        return None;
    }
    let process_id = process_id.to_owned();
    match authorization {
        PluginEndpointAuthorization::ProcessScoped =>
            Some(ProcessClaimSource::Direct(process_id)),
        PluginEndpointAuthorization::TemplateScoped => {
            let is_template = queries
                .get("template")
                .is_some_and(|value| value.eq_ignore_ascii_case("true"));
            if is_template {
                Some(ProcessClaimSource::Direct(process_id))
            } else {
                Some(ProcessClaimSource::ProcessValue(process_id))
            }
        }
        PluginEndpointAuthorization::PermissionChecked |
        PluginEndpointAuthorization::AuthenticatedOnly => None,
    }
}

#[derive(serde::Deserialize)]
struct ProcessLookupResult {
    #[serde(rename = "process_id")]
    process_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProcessLookupFailure {
    DispatcherOverloaded(String),
}

async fn get_process_id(
    state: &AppState,
    user_id: &str,
    process_value_id: &str,
    include_inactives: bool,
    request_id: uuid::Uuid
) -> Result<Option<String>, ProcessLookupFailure> {
    let inner_query = format!(
        "template=false&pid={}&includeInactives={}",
        urlencoding::encode(process_value_id),
        include_inactives
    );
    let request = PluginEndpointRequest {
        request_id: Some(request_id),
        endpoint_id: "get-process-by-id".to_owned(),
        method: PluginHttpMethod::Get,
        raw_path: "/getProcessById".to_owned(),
        base_path: "/".to_owned(),
        raw_query: Some(inner_query),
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

    // This internal authorization lookup enters the same synchronous plugin dispatcher as a
    // dynamic endpoint. Apply the same non-blocking admission gate before creating its blocking
    // task. Capacity rejection is preserved separately so it can become HTTP 503, rather than
    // being disguised as a generic authorization failure.
    let mut dispatch_permit = state
        .try_acquire_plugin_dispatch()
        .map_err(|rejection|
            ProcessLookupFailure::DispatcherOverloaded(rejection.detailed_message())
        )?;
    let plugin_host = std::sync::Arc::clone(state.plugin_host());
    let response = rocket::tokio::task::spawn_blocking(move || {
        dispatch_permit.mark_task_started();
        // This internal endpoint lookup runs against the same startup-loaded API registry
        // as public HTTP routes. It must not trigger plugin discovery from an auth guard.
        plugin_host.handle_loaded_endpoint(request)
    }).await;

    // Keep the previous authorization behavior for plugin/transport/parse failures: they produce
    // no process claim. Only dispatcher admission is promoted to an explicit overload response.
    let Ok(Ok(response)) = response else {
        return Ok(None);
    };
    if !(200..300).contains(&response.status) {
        return Ok(None);
    }

    let process = match serde_json::from_slice::<Option<ProcessLookupResult>>(&response.body) {
        Ok(process) => process,
        Err(_) => {
            return Ok(None);
        }
    };
    Ok(process.and_then(|value| value.process_id))
}

async fn get_process_id_from_query(
    state: &AppState,
    user_id: &str,
    queries: &HashMap<String, String>,
    authorization: PluginEndpointAuthorization,
    request_id: uuid::Uuid
) -> Result<Option<String>, ProcessLookupFailure> {
    match process_claim_source(authorization, queries) {
        Some(ProcessClaimSource::Direct(process_id)) => Ok(Some(process_id.to_uppercase())),
        Some(ProcessClaimSource::ProcessValue(process_value_id)) =>
            get_process_id(state, user_id, &process_value_id, false, request_id).await.map(|process_id|
                process_id.map(|id| id.to_uppercase())
            ),
        None => Ok(None),
    }
}

async fn prepare_resource_claims(
    state: &AppState,
    resource: &str,
    user_id: &str,
    user_group: &str,
    queries: &HashMap<String, String>,
    authorization: PluginEndpointAuthorization,
    request_id: uuid::Uuid
) -> Result<(String, String), AuthError> {
    let Some(process_id) = get_process_id_from_query(
        state,
        user_id,
        queries,
        authorization,
        request_id
    ).await.map_err(|failure| match failure {
        ProcessLookupFailure::DispatcherOverloaded(detail) =>
            AuthError::PluginDispatcherOverloaded(detail),
    })? else {
        // A scoped endpoint without a resolvable process identifier must never fall back to
        // the unscoped UMA check. Treat it as a denied authorization decision.
        return Err(AuthError::Forbidden);
    };

    build_resource_claim(resource, user_group, &process_id).ok_or(AuthError::Forbidden)
}

/// Builds the same Keycloak UMA resource name and base64-encoded process claim used by the
/// previous configuration-driven blacklist implementation.
fn build_resource_claim(
    resource: &str,
    user_group: &str,
    process_id: &str
) -> Option<(String, String)> {
    let claim_part = resource.strip_prefix('/')?;
    let claim_name = format!("claim-{claim_part}-{user_group}").to_lowercase();
    let mut claim_payload = serde_json::Map::new();
    claim_payload.insert(claim_name, json!([process_id]));
    let claim_token = general_purpose::STANDARD.encode(
        serde_json::Value::Object(claim_payload).to_string()
    );

    Some((format!("{resource}-{user_group}").to_lowercase(), claim_token))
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
        AuthError::PluginDispatcherOverloaded(detail) =>
            (
                Status::ServiceUnavailable,
                NetworkResponse::ServiceUnavailable {
                    message: PluginContracts::ApiContract::PLUGIN_OVERLOADED_USER_MESSAGE.to_owned(),
                    detailed_message: Some(detail),
                },
            ),
        AuthError::KeycloakError | AuthError::RefreshAttemptFailed(_) | AuthError::OtherError(_) =>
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
    state: &AppState,
    config: &MainConfig,
    user: &AuthenticateToken,
    resource: &str,
    queries: &HashMap<String, String>,
    scope: AuthScope,
    endpoint_authorization: PluginEndpointAuthorization,
    request_id: uuid::Uuid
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
        let resource_claim = match endpoint_authorization {
            PluginEndpointAuthorization::PermissionChecked => None,
            PluginEndpointAuthorization::AuthenticatedOnly => return Ok(true),
            PluginEndpointAuthorization::ProcessScoped |
            PluginEndpointAuthorization::TemplateScoped =>
                Some(
                    prepare_resource_claims(
                        state,
                        resource,
                        &user.user_id,
                        user_group,
                        queries,
                        endpoint_authorization,
                        request_id
                    ).await?
                ),
        };
        let permission_resource = match resource_claim.as_ref() {
            Some(claim) => claim.0.clone(),
            None => format!("{resource}-{user_group}"),
        };

        let keycloak_resource = match scope {
            AuthScope::Read => format!("{permission_resource}#read"),
            AuthScope::Write => format!("{permission_resource}#write"),
            AuthScope::Delete => format!("{permission_resource}#delete"),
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
        if let Some((_, claim_token)) = resource_claim.as_ref() {
            url_encoded_data.extend(
                build_form_pairs(
                    &[
                        ("claim_token_format", "urn:ietf:params:oauth:token-type:jwt"),
                        ("claim_token", claim_token.as_str()),
                    ]
                )
            );
        }

        let authorization_basic = general_purpose::STANDARD.encode(
            format!("{}:{}", main_config.oiclientid, main_config.oiclientsecret)
        );
        let decision = post_uma_decision_endpoint::<super::AuthHelper::AuthHelper::UmaDecisionResponse>(
            main_config,
            &path,
            &url_encoded_data,
            FORM_HEADER,
            &AUTHORIZATION_BASIC_HEADER.format(&[&authorization_basic]),
            "",
            &auth_url,
            request_id
        ).await;

        match decision {
            Ok(Some(decision)) if decision.result => {
                log::debug!(
                    target: crate::LOGGER_TARGET,
                    "OIDC_UMA_DECISION request_id={} outcome=granted resource={} group={} scope={:?}",
                    request_id,
                    resource,
                    user_group,
                    scope
                );
                return Ok(true);
            }
            Ok(Some(_)) | Ok(None) => {
                // A 403 in decision mode and a successful `{ result: false }` response both
                // represent a normal negative UMA decision for this group. Continue checking
                // the user's remaining MV groups.
                log::debug!(
                    target: crate::LOGGER_TARGET,
                    "OIDC_UMA_DECISION request_id={} outcome=denied resource={} group={} scope={:?}",
                    request_id,
                    resource,
                    user_group,
                    scope
                );
            }
            Err(_error) => {
                // The OIDC helper already emitted a classified UMA technical-failure log.
                // Do not log it a second time here; preserve the distinction from a normal deny.
                return Err(AuthError::KeycloakError);
            }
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

impl<'r> AuthorizeToken<'r> {
    /// Runs the common authentication flow and applies the supplied endpoint authorization policy.
    ///
    /// Static routes continue to use the request guard's default `PermissionChecked` policy.
    /// Dynamic plugin routes pass the policy declared by their `PluginEndpointDescriptor`.
    pub(crate) async fn from_request_with_policy(
        request: &'r Request<'_>,
        endpoint_authorization: PluginEndpointAuthorization
    ) -> Outcome<Self, NetworkResponse> {
        let request_id = RequestCorrelation::request_id(request);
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

        let backend_capacity_test = is_backend_capacity_test_request(request);
        if request.cookies().get(SID_TOKEN).is_none() && !backend_capacity_test {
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
                log::warn!(target: crate::LOGGER_TARGET, "AUTHENTICATION_REJECTED request_id={} resource={} error={:?}", request_id, resource, error);
                let (status, response) = auth_error_response(error);
                return Outcome::Error((status, response));
            }
            Outcome::Forward(status) => {
                return Outcome::Forward(status);
            }
        };

        let queries = parse_query_parameters(&uri);
        let scope = authorization_scope(request.method());
        let permission_result = if
            endpoint_authorization == PluginEndpointAuthorization::AuthenticatedOnly
        {
            // The session has already been validated by AuthenticateToken above. This policy
            // intentionally skips only the additional UMA permission check.
            Ok(true)
        } else if backend_capacity_test {
            // The legacy capacity-test principal remains limited to loopback GET /getPatientList.
            Ok(true)
        } else if user.component_test_session {
            // A component-test principal can only originate from AuthService's server-side test
            // session map, which is compiled only with component-test-auth in a debug build.
            // This lets Selenium exercise every static and plugin endpoint without calling UMA.
            Ok(true)
        } else {
            check_permission_with_keycloak(
                state,
                main_config,
                user,
                &resource,
                &queries,
                scope,
                endpoint_authorization,
                request_id
            ).await
        };

        match permission_result {
            Ok(true) => Outcome::Success(AuthorizeToken { user, permission: true, request_id }),
            Ok(false) => {
                let user_label = format!(
                    "\x1b[31m{} ({} {})\x1b[0m",
                    user.username,
                    user.given_name,
                    user.family_name
                );
                log::warn!(target: crate::LOGGER_TARGET, "AUTHORIZATION_DENIED request_id={} user={} resource={}", request_id, user_label, resource);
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
                log::warn!(target: crate::LOGGER_TARGET, "AUTHORIZATION_FAILED request_id={} user={} resource={} error={:?}", request_id, user_label, resource, error);
                let (status, response) = auth_error_response(error);
                Outcome::Error((status, response))
            }
        }
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for AuthorizeToken<'r> {
    type Error = NetworkResponse;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        Self::from_request_with_policy(request, PluginEndpointAuthorization::PermissionChecked).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query_map(uri: &str) -> HashMap<String, String> {
        parse_query_parameters(uri)
    }

    #[test]
    fn process_scoped_policy_uses_pid_directly() {
        let queries = query_map("/getViewByProcessId?table=patients&pid=abc-123");
        assert_eq!(
            process_claim_source(PluginEndpointAuthorization::ProcessScoped, &queries),
            Some(ProcessClaimSource::Direct("abc-123".to_owned()))
        );

        let nested_queries = query_map(
            "/getViewByProcessId?query=table%3Dpatients%26pid%3Dabc-123"
        );
        assert_eq!(
            process_claim_source(PluginEndpointAuthorization::ProcessScoped, &nested_queries),
            Some(ProcessClaimSource::Direct("abc-123".to_owned()))
        );
    }

    #[test]
    fn template_scoped_policy_uses_template_id_when_template_is_true() {
        let queries = query_map("/getFormById?query=template%3Dtrue%26pid%3Dtemplate-123");
        assert_eq!(
            process_claim_source(PluginEndpointAuthorization::TemplateScoped, &queries),
            Some(ProcessClaimSource::Direct("template-123".to_owned()))
        );
    }

    #[test]
    fn template_scoped_policy_marks_process_value_for_resolution_when_not_template() {
        let queries = query_map("/getFormById?query=template%3Dfalse%26pid%3Dprocess-value-123");
        assert_eq!(
            process_claim_source(PluginEndpointAuthorization::TemplateScoped, &queries),
            Some(ProcessClaimSource::ProcessValue("process-value-123".to_owned()))
        );
    }

    #[test]
    fn scoped_policies_require_pid_and_unscoped_policies_do_not_create_process_claims() {
        let no_pid = query_map("/getViewByProcessId?query=table%3Dpatients");
        assert_eq!(
            process_claim_source(PluginEndpointAuthorization::ProcessScoped, &no_pid),
            None
        );
        let empty_pid = query_map("/getViewByProcessId?pid=%20%20");
        assert_eq!(
            process_claim_source(PluginEndpointAuthorization::ProcessScoped, &empty_pid),
            None
        );

        let queries = query_map("/items?pid=123");
        assert_eq!(
            process_claim_source(PluginEndpointAuthorization::PermissionChecked, &queries),
            None
        );
        assert_eq!(
            process_claim_source(PluginEndpointAuthorization::AuthenticatedOnly, &queries),
            None
        );
    }

    #[test]
    fn resource_claim_uses_endpoint_resource_and_group_as_dynamic_json_key() {
        let (permission_resource, claim_token) = build_resource_claim(
            "/getviewbyprocessid",
            "mv-clinical",
            "PROCESS-123"
        ).expect("resource path must produce a claim");

        assert_eq!(permission_resource, "/getviewbyprocessid-mv-clinical");
        let decoded = general_purpose::STANDARD
            .decode(claim_token)
            .expect("claim token must be base64");
        let payload: serde_json::Value = serde_json::from_slice(&decoded)
            .expect("claim token payload must be JSON");
        assert_eq!(
            payload["claim-getviewbyprocessid-mv-clinical"],
            json!(["PROCESS-123"])
        );
    }

    #[test]
    fn resource_claim_requires_an_absolute_resource_path() {
        assert!(build_resource_claim("getviewbyprocessid", "mv-clinical", "PROCESS-123").is_none());
    }

    #[test]
    fn resource_path_normalizes_case_and_base_prefix() {
        assert_eq!(
            resource_path("/api/GetViewByProcessId?pid=1", Some("/api")),
            "/getviewbyprocessid"
        );
    }
}
