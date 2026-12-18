/// Module for handling dynamic API endpoints provided by plugins.
///
/// This module implements a dynamic routing system that allows plugins to register custom HTTP endpoints
/// that are exposed through the REST API. It provides:
///
/// - **Dynamic Route Registration**: Creates Rocket routes from plugin endpoint descriptors
/// - **Request Handling**: Processes incoming HTTP requests and delegates to plugin implementations
/// - **Authentication & Authorization**: Applies each plugin endpoint's declared policy and converts the authenticated user to a plugin principal
/// - **Request Body Validation**: Enforces size limits and content-type validation
/// - **Response Validation**: Ensures plugin responses conform to declared contracts
/// - **OpenAPI Integration**: Extends OpenAPI specifications with plugin endpoint definitions
/// - **Security**: Sanitizes headers, validates redirect locations, and prevents header injection attacks
///
/// # Key Components
///
/// - [`PluginRouteFactory`]: Factory for creating Rocket routes and OpenAPI specifications from plugin manifests
/// - [`PluginEndpointHandler`]: Implements the Rocket [`Handler`] trait for executing plugin endpoints
/// - Helper functions for request/response processing, validation, and security checks
///
/// # Request Flow
///
/// 1. Incoming request matched to a plugin endpoint route
/// 2. User authentication via [`authenticated_principal`]
/// 3. Content-type and request body validation
/// 4. Plugin execution through the explicitly owned `PluginHostInstance`
/// 5. Response validation and sanitization
/// 6. HTTP response returned to client
use crate::ApiHelper::RequestGuards::AuthorizeToken::AuthorizeToken;
use PluginContracts::{
    ApiContract::{
        PluginCatalog,
        PluginEndpointAuthorization,
        PluginEndpointDescriptor,
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginHeader,
        PluginHttpMethod,
        PluginKind,
        PluginManifest,
        PluginPrincipal,
        PluginQueryParameterDescriptor,
        MAX_PLUGIN_REQUEST_BODY_BYTES,
        PLUGIN_OVERLOADED_CODE,
        PLUGIN_OVERLOADED_USER_MESSAGE,
    },
};
use crate::ApiHelper::AppState::AppState;
use rocket::{
    Data,
    Request,
    Response,
    Route,
    data::ToByteUnit,
    http::{ Method, Status },
    request,
    route::{ self, Handler },
    tokio::io::AsyncReadExt,
};
use rocket_okapi::okapi::{
    Map as OpenApiMap,
    openapi3::{
        MediaType,
        OpenApi,
        Operation,
        Parameter,
        ParameterValue,
        PathItem,
        RefOr,
        RequestBody,
        Response as OpenApiResponse,
        Responses,
    },
};
use schemars::schema::{ InstanceType, SchemaObject };
use serde_json::{ json, Value };
use std::{ io::Cursor, panic::{ AssertUnwindSafe, catch_unwind }, time::Instant };

/// Opt-in timing for the dynamic REST handler. AUTH_TIMING separately measures authentication
/// and authorization; this event shows the remaining HTTP-to-plugin path.
struct DynamicPluginRequestTiming {
    enabled: bool,
    started: Instant,
    endpoint_id: String,
    request_id: uuid::Uuid,
    principal_guard_us: u128,
    body_read_us: u128,
    dispatch_gate_us: u128,
    blocking_schedule_us: u128,
    plugin_host_call_us: u128,
    response_validation_us: u128,
    outcome: &'static str,
}

impl DynamicPluginRequestTiming {
    fn new(endpoint_id: &str, request_id: uuid::Uuid) -> Self {
        Self {
            enabled: crate::ApiHelper::PerformanceTiming::enabled(),
            started: Instant::now(),
            endpoint_id: endpoint_id.to_owned(),
            request_id,
            principal_guard_us: 0,
            body_read_us: 0,
            dispatch_gate_us: 0,
            blocking_schedule_us: 0,
            plugin_host_call_us: 0,
            response_validation_us: 0,
            outcome: "incomplete",
        }
    }
}

impl Drop for DynamicPluginRequestTiming {
    fn drop(&mut self) {
        if !self.enabled {
            return;
        }
        log::info!(
            target: crate::LOGGER_TARGET,
            "API_PLUGIN_TIMING request_id={} stage=dynamic_endpoint endpoint_id={} outcome={} total_us={} principal_guard_us={} body_read_us={} dispatch_gate_us={} blocking_schedule_us={} plugin_host_call_us={} response_validation_us={}",
            self.request_id,
            self.endpoint_id,
            self.outcome,
            self.started.elapsed().as_micros(),
            self.principal_guard_us,
            self.body_read_us,
            self.dispatch_gate_us,
            self.blocking_schedule_us,
            self.plugin_host_call_us,
            self.response_validation_us,
        );
    }
}

async fn read_request_body<'r>(
    data: Data<'r>,
    endpoint: &PluginEndpointDescriptor
) -> Result<Vec<u8>, route::Outcome<'r>> {
    let Some(configured_limit) = endpoint.max_body_bytes else {
        return Ok(Vec::new());
    };

    if configured_limit == 0 || configured_limit > MAX_PLUGIN_REQUEST_BODY_BYTES {
        return Err(
            plugin_error_outcome(
                PluginEndpointError::internal(
                    "plugin_body_limit_invalid",
                    "The plugin endpoint has an invalid request body limit",
                    format!(
                        "Configured limit {configured_limit} must be between 1 and {MAX_PLUGIN_REQUEST_BODY_BYTES} bytes"
                    )
                )
            )
        );
    }

    let limit = configured_limit;
    let mut stream = data.open(limit.saturating_add(1).bytes());
    let mut body = Vec::new();
    if let Err(error) = stream.read_to_end(&mut body).await {
        return Err(
            plugin_error_outcome(
                PluginEndpointError::internal(
                    "plugin_request_body_read_failed",
                    "The request body could not be read",
                    error.to_string()
                )
            )
        );
    }

    if (body.len() as u64) > limit {
        return Err(
            plugin_error_outcome(
                PluginEndpointError::new(
                    413,
                    "plugin_request_body_too_large",
                    "The request body is too large",
                    Some(format!("Maximum accepted size is {limit} bytes"))
                )
            )
        );
    }

    Ok(body)
}

async fn authenticated_principal<'r>(
    request: &'r Request<'_>,
    endpoint_authorization: PluginEndpointAuthorization
) -> Result<PluginPrincipal, route::Outcome<'r>> {
    let authorization = match AuthorizeToken::from_request_with_policy(
        request,
        endpoint_authorization
    ).await {
        request::Outcome::Success(authorization) => authorization,
        request::Outcome::Error((_status, response)) => {
            return Err(route::Outcome::from(request, response));
        }
        request::Outcome::Forward(status) => {
            return Err(route::Outcome::Error(status));
        }
    };

    crate::RestApi::LogAuthorizedUser(request.uri().path().as_str(), authorization.user, authorization.request_id);
    Ok(PluginPrincipal {
        user_id: authorization.user.user_id.clone(),
        username: authorization.user.username.clone(),
        given_name: authorization.user.given_name.clone(),
        family_name: authorization.user.family_name.clone(),
        groups: authorization.user.groups.clone(),
        session_id: authorization.user.session_key.clone(),
    })
}

fn plugin_error_outcome<'r>(mut error: PluginEndpointError) -> route::Outcome<'r> {
    if !(400..=599).contains(&error.status) {
        error = PluginEndpointError::internal(
            "plugin_error_status_invalid",
            "The plugin returned an invalid error status",
            error.status.to_string()
        );
    }

    let body = serde_json
        ::to_vec(&error)
        .unwrap_or_else(|_| {
            br#"{"status":500,"code":"plugin_error_serialization_failed","user_message":"The plugin error could not be serialized","detailed_message":null}"#.to_vec()
        });
    plugin_response_outcome(PluginEndpointResponse {
        status: error.status,
        content_type: "application/json".to_owned(),
        headers: Vec::new(),
        body,
    })
}

fn validate_plugin_response(
    endpoint: &PluginEndpointDescriptor,
    response: PluginEndpointResponse
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    // A successful handler result must not smuggle an error status through a
    // success payload. All 4xx/5xx responses must use PluginEndpointError so the
    // API can return the same error envelope for every plugin.
    if !((200..=299).contains(&response.status) || response.status == 303) {
        return Err(
            PluginEndpointError::internal(
                "plugin_response_status_invalid",
                "The plugin returned an invalid success status",
                format!("Successful plugin responses must use 2xx or 303, got {}", response.status)
            )
        );
    }

    if response.status == 204 && !response.body.is_empty() {
        return Err(
            PluginEndpointError::internal(
                "plugin_no_content_body",
                "A no-content response must have an empty body",
                format!(
                    "Endpoint '{}' returned {} body bytes with HTTP 204",
                    endpoint.id,
                    response.body.len()
                )
            )
        );
    }

    // A 204 response has no representation, so `produces` / Content-Type does
    // not apply to it.
    if response.status != 204 && !response.content_type.eq_ignore_ascii_case(&endpoint.produces) {
        return Err(
            PluginEndpointError::internal(
                "plugin_response_content_type_mismatch",
                "The plugin returned an undeclared content type",
                format!(
                    "Endpoint '{}' declares '{}' but returned '{}'",
                    endpoint.id,
                    endpoint.produces,
                    response.content_type
                )
            )
        );
    }

    Ok(response)
}

fn plugin_response_outcome<'r>(response: PluginEndpointResponse) -> route::Outcome<'r> {
    let status = Status::new(response.status);
    let no_content = response.status == 204;
    let mut builder = Response::build();
    builder.status(status);
    if !no_content {
        builder.raw_header("Content-Type", sanitize_header_value(&response.content_type));
    }

    for PluginHeader { name, value } in response.headers {
        if !header_is_safe(&value) {
            continue;
        }

        let canonical_name = match name.trim().to_ascii_lowercase().as_str() {
            "location" if is_safe_local_location(&value) => Some("Location"),
            "cache-control" => Some("Cache-Control"),
            "etag" => Some("ETag"),
            "last-modified" => Some("Last-Modified"),
            _ => None,
        };
        if let Some(canonical_name) = canonical_name {
            builder.raw_header(canonical_name, value);
        }
    }

    // RFC 9110: 204 responses have no content. Avoid adding body and
    // representation headers (including Content-Type) for no-content results.
    if !no_content {
        let body_length = response.body.len();
        builder.sized_body(body_length, Cursor::new(response.body));
    }
    route::Outcome::Success(builder.finalize())
}

fn rocket_method(method: PluginHttpMethod) -> Method {
    match method {
        PluginHttpMethod::Get => Method::Get,
        PluginHttpMethod::Post => Method::Post,
        PluginHttpMethod::Put => Method::Put,
        PluginHttpMethod::Patch => Method::Patch,
        PluginHttpMethod::Delete => Method::Delete,
    }
}

fn normalize_base_path(base_path: &str) -> String {
    let trimmed = base_path.trim();
    if trimmed.is_empty() || trimmed == "/" {
        "/".to_owned()
    } else {
        format!("/{}", trimmed.trim_matches('/'))
    }
}

fn sanitize_header_value(value: &str) -> String {
    if header_is_safe(value) && !value.trim().is_empty() {
        value.to_owned()
    } else {
        "application/octet-stream".to_owned()
    }
}

fn header_is_safe(value: &str) -> bool {
    !value.contains('\r') && !value.contains('\n')
}

fn is_safe_local_location(value: &str) -> bool {
    value.starts_with('/') &&
        !value.starts_with("//") &&
        !value.contains('\\') &&
        !value.chars().any(char::is_control) &&
        !value.chars().any(char::is_whitespace) &&
        header_is_safe(value)
}

fn openapi_content(content_type: &str, example: Option<&Value>) -> OpenApiMap<String, MediaType> {
    let mut content = OpenApiMap::new();

    content.insert(content_type.to_owned(), MediaType {
        schema: Some(SchemaObject::default()),
        example: example.cloned(),
        ..Default::default()
    });

    content
}

fn openapi_query_parameter(parameter: &PluginQueryParameterDescriptor) -> RefOr<Parameter> {
    let schema = SchemaObject {
        instance_type: Some(InstanceType::String.into()),
        format: parameter.multiline.then(|| super::query::MULTILINE_FORMAT.to_owned()),
        ..Default::default()
    };

    RefOr::Object(Parameter {
        name: parameter.name.clone(),
        location: "query".to_owned(),
        description: parameter.description.clone(),
        required: parameter.required,
        deprecated: false,
        allow_empty_value: false,
        value: ParameterValue::Schema {
            style: None,
            explode: None,
            allow_reserved: false,
            schema,
            example: parameter.example.clone().map(Value::String),
            examples: None,
        },
        extensions: Default::default(),
    })
}

fn openapi_operation(
    plugin_manifest: &PluginManifest,
    endpoint: &PluginEndpointDescriptor
) -> Operation {
    let request_body = endpoint.consumes.as_deref().map(|content_type| {
        let request_body_contract = endpoint.request_body.as_ref();

        RefOr::Object(RequestBody {
            description: request_body_contract.and_then(|body| body.description.clone()),
            required: true,
            content: openapi_content(
                content_type,
                request_body_contract.and_then(|body| body.example.as_ref())
            ),
            ..Default::default()
        })
    });

    let mut responses = Responses::default();

    responses.responses.insert(
        "200".to_owned(),
        RefOr::Object(OpenApiResponse {
            description: "Successful plugin response".to_owned(),
            content: openapi_content(&endpoint.produces, None),
            ..Default::default()
        })
    );

    // GET endpoints are read contracts; only command-like methods advertise
    // the optional 204 no-content success response.
    if
        matches!(
            endpoint.method,
            PluginHttpMethod::Post |
                PluginHttpMethod::Put |
                PluginHttpMethod::Patch |
                PluginHttpMethod::Delete
        )
    {
        responses.responses.insert(
            "204".to_owned(),
            RefOr::Object(OpenApiResponse {
                description: "Successful command without a response body".to_owned(),
                ..Default::default()
            })
        );
    }

    for (status, description) in [
        ("400", "Invalid plugin request"),
        ("401", "Authentication required or failed"),
        ("403", "Authenticated user is not authorized"),
        ("404", "Plugin resource not found"),
        ("413", "Request body is too large"),
        ("415", "Unsupported media type"),
        ("503", "Plugin dispatcher is at capacity"),
        ("500", "Plugin execution failed"),
    ] {
        responses.responses.insert(
            status.to_owned(),
            RefOr::Object(OpenApiResponse {
                description: description.to_owned(),
                ..Default::default()
            })
        );
    }

    let mut operation = Operation {
        operation_id: Some(format!("{}_{}", plugin_manifest.name, endpoint.id.replace('-', "_"))),
        tags: vec![endpoint.tag.clone().unwrap_or_else(|| plugin_manifest.name.clone())],
        summary: endpoint.summary.clone(),
        description: endpoint.description.clone(),
        parameters: endpoint.query_parameters.iter().map(openapi_query_parameter).collect(),
        request_body,
        responses,
        ..Default::default()
    };

    // Keep the OpenAPI tag text contract-neutral. Swagger UI uses this extension to add a
    // visually separated "(domain plugin)" suffix to the matching tag heading.
    if plugin_manifest.kind == PluginKind::Domain {
        operation.extensions.insert(
            "x-ezf-plugin-kind".to_owned(),
            Value::String("domain".to_owned())
        );
        // Deliberately expose only the small, presentation-safe subset needed by Swagger UI.
        // The complete manifest remains behind the existing authenticated catalog endpoint.
        let mut plugin_info =
            json!({
            "name": plugin_manifest.name,
            "version": plugin_manifest.version,
            "endpointCount": plugin_manifest.endpoints.len(),
        });
        if let Some(description) = plugin_manifest.description.as_deref() {
            // Keep this extension allow-listed and plain-text; the Swagger UI renders it via
            // textContent, never as HTML or Markdown.
            plugin_info["description"] = Value::String(description.to_owned());
        }
        operation.extensions.insert("x-ezf-plugin-info".to_owned(), plugin_info);
    }

    operation
}

#[derive(Clone)]
struct PluginEndpointHandler {
    endpoint: PluginEndpointDescriptor,
    base_path: String,
}

fn spec_plugin_manifest<'a>(
    catalog: &'a PluginCatalog,
    plugin_name: &str
) -> Result<&'a PluginManifest, String> {
    catalog.plugins
        .get(plugin_name)
        .ok_or_else(|| format!("Plugin '{}' is missing from its catalog", plugin_name))
}

pub(crate) struct PluginRouteFactory;

impl PluginRouteFactory {
    fn operation_slot(
        path_item: &mut PathItem,
        method: PluginHttpMethod
    ) -> &mut Option<Operation> {
        match method {
            PluginHttpMethod::Get => &mut path_item.get,
            PluginHttpMethod::Post => &mut path_item.post,
            PluginHttpMethod::Put => &mut path_item.put,
            PluginHttpMethod::Patch => &mut path_item.patch,
            PluginHttpMethod::Delete => &mut path_item.delete,
        }
    }

    pub(crate) fn routes(catalog: &PluginCatalog, base_path: &str) -> Result<Vec<Route>, String> {
        catalog.endpoints
            .iter()
            .map(|binding| {
                let handler = PluginEndpointHandler {
                    endpoint: binding.endpoint.clone(),
                    base_path: normalize_base_path(base_path),
                };
                let method = rocket_method(binding.endpoint.method);
                let path = binding.endpoint.path.clone();
                let mut route = catch_unwind(
                    AssertUnwindSafe(|| { Route::new(method, &path, handler) })
                ).map_err(|_| {
                    format!(
                        "Rocket rejected plugin route {} {} from '{}'",
                        binding.endpoint.method,
                        binding.endpoint.path,
                        binding.plugin_name
                    )
                })?;
                route.name = Some(
                    format!("{}::{}", binding.plugin_name, binding.endpoint.id).into()
                );
                Ok(route)
            })
            .collect()
    }

    pub(crate) fn extend_openapi(
        spec: &mut OpenApi,
        catalog: &PluginCatalog
    ) -> Result<(), String> {
        if spec.openapi.trim().is_empty() {
            return Err("The base OpenAPI document has no version".to_owned());
        }

        for binding in &catalog.endpoints {
            let endpoint = &binding.endpoint;
            let plugin_manifest = spec_plugin_manifest(catalog, &binding.plugin_name)?;
            let operation = openapi_operation(plugin_manifest, endpoint);
            let path_item = spec.paths.entry(endpoint.path.clone()).or_default();
            let slot = PluginRouteFactory::operation_slot(path_item, endpoint.method);

            if slot.is_some() {
                return Err(
                    format!("OpenAPI operation collision for {} {}", endpoint.method, endpoint.path)
                );
            }

            *slot = Some(operation);
        }

        Ok(())
    }
}

#[rocket::async_trait]
impl Handler for PluginEndpointHandler {
    async fn handle<'r>(&self, request: &'r Request<'_>, data: Data<'r>) -> route::Outcome<'r> {
        let request_id = crate::ApiHelper::ApiFairings::RequestCorrelation::request_id(request);
        let mut timing = DynamicPluginRequestTiming::new(&self.endpoint.id, request_id);
        let principal_started = Instant::now();
        let principal = match authenticated_principal(
            request,
            self.endpoint.authorization
        ).await {
            Ok(principal) => {
                timing.principal_guard_us = principal_started.elapsed().as_micros();
                principal
            }
            Err(outcome) => {
                timing.principal_guard_us = principal_started.elapsed().as_micros();
                timing.outcome = "authentication_or_authorization_error";
                return outcome;
            }
        };

        if let Some(expected) = self.endpoint.consumes.as_deref() {
            let content_type_matches = if expected.eq_ignore_ascii_case("application/json") {
                request.content_type().is_some_and(|content_type| content_type.is_json())
            } else {
                request
                    .content_type()
                    .is_some_and(|content_type|
                        content_type.to_string().eq_ignore_ascii_case(expected)
                    )
            };

            if !content_type_matches {
                timing.outcome = "unsupported_media_type";
                return plugin_error_outcome(
                    PluginEndpointError::new(
                        415,
                        "unsupported_media_type",
                        "The request content type is not supported",
                        Some(format!("Expected '{expected}'"))
                    )
                );
            }
        }

        let body_started = Instant::now();
        let body = match read_request_body(data, &self.endpoint).await {
            Ok(body) => {
                timing.body_read_us = body_started.elapsed().as_micros();
                body
            }
            Err(outcome) => {
                timing.body_read_us = body_started.elapsed().as_micros();
                timing.outcome = "request_body_error";
                return outcome;
            }
        };

        let event_session_id = principal.session_id.clone();
        let event_endpoint_id = self.endpoint.id.clone();
        let event_endpoint_path = self.endpoint.path.clone();
        let event_method = self.endpoint.method;
        let is_mutating_request = !matches!(event_method, PluginHttpMethod::Get);
        let plugin_request = PluginEndpointRequest {
            request_id: Some(request_id),
            endpoint_id: self.endpoint.id.clone(),
            method: self.endpoint.method,
            raw_path: request.uri().path().as_str().to_owned(),
            base_path: self.base_path.clone(),
            raw_query: request
                .uri()
                .query()
                .map(|query| query.as_str().to_owned()),
            content_type: request.content_type().map(ToString::to_string),
            body,
            principal,
        };

        // Admission happens before `spawn_blocking`: when the dispatcher is saturated we reject
        // immediately instead of adding more work to Tokio's blocking queue. The permit moves into
        // the closure and remains held until the synchronous plugin call has actually returned.
        let state = match request.rocket().state::<AppState>() {
            Some(state) => state,
            None => {
                timing.outcome = "application_state_unavailable";
                return plugin_error_outcome(
                    PluginEndpointError::internal(
                        "application_state_unavailable",
                        "The application is not ready to dispatch plugin requests",
                        "AppState was not registered with Rocket"
                    )
                );
            }
        };
        let gate_started = Instant::now();
        let mut dispatch_permit = match state.try_acquire_plugin_dispatch() {
            Ok(permit) => permit,
            Err(rejection) => {
                timing.dispatch_gate_us = gate_started.elapsed().as_micros();
                timing.outcome = "api_dispatch_rejected";
                return plugin_error_outcome(
                    PluginEndpointError::new(
                        503,
                        PLUGIN_OVERLOADED_CODE,
                        PLUGIN_OVERLOADED_USER_MESSAGE,
                        Some(rejection.detailed_message())
                    )
                );
            }
        };
        timing.dispatch_gate_us = gate_started.elapsed().as_micros();

        let plugin_host = std::sync::Arc::clone(state.plugin_host());
        let blocking_started = Instant::now();
        let execution = rocket::tokio::task::spawn_blocking(move || {
            let blocking_schedule_us = blocking_started.elapsed().as_micros();
            dispatch_permit.mark_task_started();
            let plugin_host_started = Instant::now();
            // HTTP routes are built from the startup plugin catalog. Dispatch only to that
            // loaded registry; request handling must never trigger plugin discovery.
            let result = plugin_host.handle_loaded_endpoint(plugin_request);
            (result, blocking_schedule_us, plugin_host_started.elapsed().as_micros())
        }).await;

        match execution {
            Ok((result, blocking_schedule_us, plugin_host_call_us)) => {
                timing.blocking_schedule_us = blocking_schedule_us;
                timing.plugin_host_call_us = plugin_host_call_us;
                match result {
                    Ok(response) => {
                        let validation_started = Instant::now();
                        let validated = validate_plugin_response(&self.endpoint, response);
                        timing.response_validation_us = validation_started.elapsed().as_micros();
                        match validated {
                            Ok(response) => {
                                timing.outcome = "success";
                                if is_mutating_request && (200..300).contains(&response.status) {
                                    let method = match event_method {
                                        PluginHttpMethod::Get => "GET",
                                        PluginHttpMethod::Post => "POST",
                                        PluginHttpMethod::Put => "PUT",
                                        PluginHttpMethod::Patch => "PATCH",
                                        PluginHttpMethod::Delete => "DELETE",
                                    };
                                    if let Err(error) = state.event_hub().publish_to_session(
                                        &event_session_id,
                                        "plugin.operation.completed",
                                        None,
                                        serde_json::json!({
                                            "endpoint_id": event_endpoint_id,
                                            "path": event_endpoint_path,
                                            "method": method,
                                            "status": response.status,
                                        }),
                                    ) {
                                        log::debug!(
                                            target: crate::LOGGER_TARGET,
                                            "Unable to publish plugin operation event request_id={} error={}",
                                            request_id,
                                            error
                                        );
                                    }
                                }
                                plugin_response_outcome(response)
                            }
                            Err(error) => {
                                timing.outcome = "response_validation_error";
                                plugin_error_outcome(error)
                            }
                        }
                    }
                    Err(error) => {
                        timing.outcome = "plugin_host_error";
                        log::warn!(
                            target: crate::LOGGER_TARGET,
                            "Plugin endpoint '{}' returned HTTP {} ({}): {}",
                            self.endpoint.id,
                            error.status,
                            error.code.as_str(),
                            error.user_message.as_str()
                        );
                        plugin_error_outcome(error)
                    }
                }
            }
            Err(error) => {
                timing.outcome = "blocking_task_error";
                plugin_error_outcome(
                    PluginEndpointError::internal(
                        "plugin_endpoint_task_failed",
                        "The plugin endpoint could not be completed",
                        error.to_string()
                    )
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn domain_plugin_openapi_operation_is_marked_without_changing_its_tag() {
        let mut manifest = PluginManifest::new("PatientMaster", "1.0.0", PluginKind::Domain);
        manifest.endpoints.push(
            PluginEndpointDescriptor::get("get-patients", "/getPatients").documented(
                "Patient master data",
                "Returns patients",
                None::<String>
            )
        );

        let catalog = PluginCatalog::from_manifests([manifest]).unwrap();
        let mut spec = OpenApi::new();
        PluginRouteFactory::extend_openapi(&mut spec, &catalog).unwrap();

        let value = serde_json::to_value(spec).unwrap();
        let operation = &value["paths"]["/getPatients"]["get"];
        assert_eq!(operation["tags"][0], "Patient master data");
        assert_eq!(operation["x-ezf-plugin-kind"], "domain");
        assert_eq!(operation["x-ezf-plugin-info"]["name"], "PatientMaster");
        assert_eq!(operation["x-ezf-plugin-info"]["version"], "1.0.0");
        assert_eq!(operation["x-ezf-plugin-info"]["endpointCount"], 1);
        assert_eq!(operation["x-ezf-plugin-info"].as_object().unwrap().len(), 3);
    }

    #[test]
    fn domain_plugin_description_is_exposed_as_optional_swagger_metadata() {
        let mut manifest = PluginManifest::new(
            "PatientMaster",
            "1.0.0",
            PluginKind::Domain
        ).with_description("Provides access to patient master data and patient records.");
        manifest.endpoints.push(
            PluginEndpointDescriptor::get("get-patients", "/getPatients").documented(
                "Patient master data",
                "Returns patients",
                None::<String>
            )
        );

        let catalog = PluginCatalog::from_manifests([manifest]).unwrap();
        let mut spec = OpenApi::new();
        PluginRouteFactory::extend_openapi(&mut spec, &catalog).unwrap();

        let value = serde_json::to_value(spec).unwrap();
        let info = &value["paths"]["/getPatients"]["get"]["x-ezf-plugin-info"];
        assert_eq!(
            info["description"],
            "Provides access to patient master data and patient records."
        );
        assert_eq!(info["name"], "PatientMaster");
        assert_eq!(info["version"], "1.0.0");
        assert_eq!(info["endpointCount"], 1);
        assert_eq!(info.as_object().unwrap().len(), 4);
    }

    #[test]
    fn data_source_plugin_openapi_operation_is_not_marked_as_domain() {
        let mut manifest = PluginManifest::new(
            "ExampleDataSource",
            "1.0.0",
            PluginKind::DataSource
        );
        manifest.endpoints.push(PluginEndpointDescriptor::get("list", "/list"));

        let catalog = PluginCatalog::from_manifests([manifest]).unwrap();
        let mut spec = OpenApi::new();
        PluginRouteFactory::extend_openapi(&mut spec, &catalog).unwrap();

        let value = serde_json::to_value(spec).unwrap();
        let operation = &value["paths"]["/list"]["get"];
        assert!(operation.get("x-ezf-plugin-kind").is_none());
        assert!(operation.get("x-ezf-plugin-info").is_none());
    }

    #[test]
    fn openapi_extension_does_not_duplicate_response_keys() {
        let mut manifest = PluginManifest::new("Example", "1.0.0", PluginKind::Domain);

        manifest.endpoints.push(PluginEndpointDescriptor::get("example", "/example"));

        let catalog = PluginCatalog::from_manifests([manifest]).unwrap();

        let mut spec = OpenApi::new();

        PluginRouteFactory::extend_openapi(&mut spec, &catalog).unwrap();

        assert_eq!(spec.openapi, OpenApi::default_version());

        let operation = spec.paths
            .get("/example")
            .and_then(|path| path.get.as_ref())
            .expect("GET /example is missing");

        assert!(operation.responses.responses.contains_key("200"));
        assert!(operation.responses.responses.contains_key("503"));

        assert!(
            operation.responses.extensions.is_empty(),
            "Response codes were copied into OpenAPI extensions"
        );
    }

    #[test]
    fn factory_builds_one_route_per_catalog_endpoint() {
        let mut manifest = PluginManifest::new("Example", "1.0.0", PluginKind::Domain);
        manifest.endpoints.push(PluginEndpointDescriptor::get("example", "/example"));
        let catalog = PluginCatalog::from_manifests([manifest]).unwrap();
        assert_eq!(PluginRouteFactory::routes(&catalog, "/api").unwrap().len(), 1);
    }

    #[test]
    fn openapi_is_extended_with_plugin_operation() {
        let mut manifest = PluginManifest::new("Example", "1.0.0", PluginKind::Domain);
        manifest.endpoints.push(PluginEndpointDescriptor::get("example", "/example"));
        let catalog = PluginCatalog::from_manifests([manifest]).unwrap();
        let mut spec = OpenApi::new();
        PluginRouteFactory::extend_openapi(&mut spec, &catalog).unwrap();
        let value = serde_json::to_value(spec).unwrap();
        assert!(value["paths"]["/example"]["get"].is_object());
    }

    #[test]
    fn openapi_includes_declared_plugin_query_parameter() {
        let mut manifest = PluginManifest::new("Example", "1.0.0", PluginKind::Domain);
        manifest.endpoints.push(
            PluginEndpointDescriptor::get("example", "/example").query_parameter(
                PluginQueryParameterDescriptor::required("query")
                    .documented("JSON encoded plugin query")
                    .example("template=true&pid=123")
                    .multiline()
            )
        );

        let catalog = PluginCatalog::from_manifests([manifest]).unwrap();
        let mut spec = OpenApi::new();
        PluginRouteFactory::extend_openapi(&mut spec, &catalog).unwrap();

        let value = serde_json::to_value(spec).unwrap();
        let parameter = &value["paths"]["/example"]["get"]["parameters"][0];

        assert_eq!(parameter["name"], "query");
        assert_eq!(parameter["in"], "query");
        assert_eq!(parameter["required"], true);
        assert_eq!(parameter["schema"]["type"], "string");
        assert_eq!(parameter["schema"]["format"], crate::RestApi::query::MULTILINE_FORMAT);
        assert_eq!(parameter["example"], "template=true&pid=123");
    }

    #[test]
    fn openapi_includes_declared_plugin_request_body_example() {
        let mut manifest = PluginManifest::new("Example", "1.0.0", PluginKind::Domain);
        manifest.endpoints.push(
            PluginEndpointDescriptor::post("upload", "/upload")
                .json_body(1024)
                .request_body_description("Example upload payload")
                .request_body_example(
                    serde_json::json!({
                    "patient_ids": [
                        "00000000-0000-0000-0000-000000000001"
                    ]
                })
                )
        );

        let catalog = PluginCatalog::from_manifests([manifest]).unwrap();
        let mut spec = OpenApi::new();
        PluginRouteFactory::extend_openapi(&mut spec, &catalog).unwrap();

        let value = serde_json::to_value(spec).unwrap();
        let request_body = &value["paths"]["/upload"]["post"]["requestBody"];
        let media_type = &request_body["content"]["application/json"];

        assert_eq!(request_body["description"], "Example upload payload");
        assert_eq!(media_type["example"]["patient_ids"][0], "00000000-0000-0000-0000-000000000001");
    }

    #[test]
    fn rejects_undeclared_plugin_response_content_type() {
        let endpoint = PluginEndpointDescriptor::get("example", "/example");
        let response = PluginEndpointResponse {
            status: 200,
            content_type: "text/html".to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        };

        let error = validate_plugin_response(&endpoint, response).unwrap_err();
        assert_eq!(error.code, "plugin_response_content_type_mismatch");
    }

    #[test]
    fn rejects_error_statuses_returned_as_success_responses() {
        let endpoint = PluginEndpointDescriptor::get("example", "/example");
        let response = PluginEndpointResponse {
            status: 500,
            content_type: "application/json".to_owned(),
            headers: Vec::new(),
            body: br#"{"error":"failed"}"#.to_vec(),
        };

        let error = validate_plugin_response(&endpoint, response).unwrap_err();
        assert_eq!(error.code, "plugin_response_status_invalid");
        assert_eq!(error.status, 500);
    }

    #[test]
    fn allows_no_content_for_endpoints_without_a_json_representation() {
        let endpoint = PluginEndpointDescriptor::post("example", "/example");
        let mut endpoint = endpoint;
        endpoint.produces = "text/plain".to_owned();

        let validated = validate_plugin_response(
            &endpoint,
            PluginEndpointResponse::no_content()
        ).expect("204 has no representation content type to validate");
        assert_eq!(validated.status, 204);
    }

    #[test]
    fn rejects_a_204_response_with_a_body() {
        let endpoint = PluginEndpointDescriptor::post("example", "/example");
        let response = PluginEndpointResponse {
            status: 204,
            content_type: "application/json".to_owned(),
            headers: Vec::new(),
            body: b"null".to_vec(),
        };

        let error = validate_plugin_response(&endpoint, response).unwrap_err();
        assert_eq!(error.code, "plugin_no_content_body");
    }

    #[test]
    fn accepts_only_local_redirect_locations() {
        assert!(is_safe_local_location("/api/example?query=value"));
        assert!(!is_safe_local_location("https://example.org"));
        assert!(!is_safe_local_location("//example.org"));
        assert!(!is_safe_local_location("/example\\redirect"));
        assert!(!is_safe_local_location("/example\nredirect"));
    }
}
