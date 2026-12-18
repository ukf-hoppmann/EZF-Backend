/// Static API endpoints module for handling OIDC authentication, version information,
/// patient data management, and logging operations.
///
/// This module provides REST API endpoints for:
/// - OIDC/Keycloak-based login and logout flows with state validation
/// - Patient data retrieval and persistence with query filtering
/// - Backend version information retrieval
/// - UI interaction logging with customizable log levels
/// - Swagger/OpenAPI documentation assets
///
/// # Authentication
/// Most endpoints require an `AuthorizeToken` guard for authorization.
/// The module implements constant-time comparison for OAuth state validation
/// to prevent timing attacks.
///
/// # Features
/// - OAuth 2.0/OIDC authentication flow with secure state cookie handling
/// - Patient list retrieval with optional query parameters
/// - Patient data persistence with error handling
/// - Structured logging from UI with user context
/// - Configurable secure cookie settings based on deployment environment
///
/// # Security Considerations
/// - OAuth state is validated using constant-time comparison
/// - State cookies are HTTP-only, secure, and SameSite=Lax
/// - State cookies expire after 10 minutes
/// - Bearer token validation on protected endpoints
#[cfg(all(feature = "component-test-auth", debug_assertions))]
use std::env;
use crate::ApiHelper::RequestGuards::NetworkResponse::NetworkResponse;
use crate::ApiHelper::AppState::AppState;
use crate::ApiHelper::BackendEventHub::{
    BackendEvent,
    BackendEventHub,
    EventReceive,
    EventSubscription,
};
use PluginHost::PluginHostInstance::{ PluginHostInstance, PluginHealthState };
use rocket::State;
use rocket::response::stream::{ Event, EventStream };
use std::time::Duration;
use rocket::serde::json::Json;
use crate::RestApi::LogFromUx;
use crate::ApiHelper::RequestGuards::AuthorizeToken::AuthorizeToken;
use crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken;
use crate::ApiHelper::ApiFairings::RequestCorrelation::RequestCorrelationId;
use crate::ApiHelper::RequestGuards::{ AuthError, SID_TOKEN };
use crate::{ ApiHelper::RequestGuards::{ Redirector::Redirector } };
use PluginContracts::ApiContract::{ PluginKind, PluginManifest };
use rocket::response::content::{ RawCss, RawJavaScript };
use rocket::{ get, options, post };
#[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
use base64::Engine;
#[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
use rand::TryRngCore;
use rocket::http::Status;
use rocket::form::FromForm;
use rocket_okapi::openapi;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Debug, FromForm)]
pub struct RedirectQuery {
    pub state: Option<String>,
    pub session_state: Option<String>,
    pub iss: Option<String>,
    pub code: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReadinessResponse {
    pub status: String,
    /// `ok`, `empty`, `inconsistent`, `unavailable` or `not_checked`.
    pub api_registry: String,
    /// Active Domain API endpoint routes, including the owning plugin name.
    pub active_api_endpoints: Vec<String>,
    /// Kept as a stable response key; contains active manifest endpoints missing from the route index.
    pub missing_required_api_endpoints: Vec<String>,
    /// Kept as a stable response key; contains unhealthy owners of active Domain API endpoints.
    pub unhealthy_required_api_plugins: Vec<String>,
    pub database: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AuthenticationResponse {
    pub authenticated: bool,
    pub user: String,
}

/// Request data captured by a Rocket guard because `&Request` itself is not a route guard.
/// The browser's existing `GET /login` navigation cannot attach a test-only API-key header, so
/// the debug-only test route relies on explicit runtime opt-in and a local/isolated test network.
#[cfg(all(feature = "component-test-auth", debug_assertions))]
#[derive(Debug)]
pub struct ComponentTestAuthRequest {
    remote: Option<std::net::SocketAddr>,
    host_domain: Option<String>,
}

#[cfg(all(feature = "component-test-auth", debug_assertions))]
#[rocket::async_trait]
impl<'r> rocket::request::FromRequest<'r> for ComponentTestAuthRequest {
    type Error = std::convert::Infallible;

    async fn from_request(
        request: &'r rocket::Request<'_>
    ) -> rocket::request::Outcome<Self, Self::Error> {
        rocket::request::Outcome::Success(Self {
            remote: request.remote(),
            host_domain: request.host().map(|host| host.domain().to_string().to_ascii_lowercase()),
        })
    }
}

/// When the explicit debug-only component-test feature and runtime opt-in are enabled, the
/// normal browser entry point `GET /login` creates a synthetic server-side session and redirects
/// back to the configured frontend. This makes the existing UI login button work unchanged.
/// Without the feature, the regular GET handler below performs the normal OIDC redirect.
#[cfg(all(feature = "component-test-auth", debug_assertions))]
#[get("/login")]
pub fn component_test_login(
    request: ComponentTestAuthRequest,
    state: &State<AppState>,
    cookies: &rocket::http::CookieJar<'_>,
    correlation: RequestCorrelationId
) -> Result<Redirector, NetworkResponse> {
    if env::var("EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN").ok().as_deref() != Some("1") {
        return Err(
            NetworkResponse::Forbidden("Component-test auto-login is not enabled".to_owned())
        );
    }

    if !component_test_client_is_allowed(&request) {
        return Err(
            NetworkResponse::Forbidden(
                "Component-test authentication is restricted to the local test network".to_owned()
            )
        );
    }

    let session_token = state.auth().create_component_test_session(Some(correlation.0));
    cookies.add(state.cookie_policy().component_test_session_cookie(&session_token));

    Ok(Redirector::to(state.config().redirectafterlogin.clone()))
}

#[cfg(all(feature = "component-test-auth", debug_assertions))]
fn component_test_client_is_allowed(request: &ComponentTestAuthRequest) -> bool {
    // Explicit override is intended only for an isolated test network (for example, a Selenium
    // runner in a dedicated container). It never enables the route in a release build.
    if env::var("EZF_COMPONENT_TEST_AUTH_ALLOW_NON_LOOPBACK").ok().as_deref() == Some("1") {
        return true;
    }

    // Rocket's in-process local client has no TCP peer. Allow it only while compiling unit tests;
    // a running debug server requires both a loopback peer and a localhost-style Host header.
    if cfg!(test) && request.remote.is_none() {
        return true;
    }

    let loopback_peer = request.remote.is_some_and(|peer| peer.ip().is_loopback());
    let loopback_host = request.host_domain
        .as_deref()
        .is_some_and(|domain| {
            domain == "localhost" ||
                domain.ends_with(".localhost") ||
                domain.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
        });
    loopback_peer && loopback_host
}

fn resolve_log_level(log_level: &str) -> Option<log::LevelFilter> {
    match log_level.trim().to_ascii_lowercase().as_str() {
        "debug" => Some(log::LevelFilter::Debug),
        "info" => Some(log::LevelFilter::Info),
        "warn" => Some(log::LevelFilter::Warn),
        "error" => Some(log::LevelFilter::Error),
        "trace" => Some(log::LevelFilter::Trace),
        "off" => None,
        _ => None,
    }
}

fn log_invalid_level(log_level: &str, request_id: uuid::Uuid) {
    log::error!(
        target: crate::USERINTERFACE_LOGGER_TARGET,
        "request_id={} Wrong log level: {}",
        request_id,
        log_level
    );
}

fn log_ux_part(
    level: log::LevelFilter,
    label: &str,
    value: &str,
    user_prefix: Option<&str>,
    request_id: uuid::Uuid
) {
    let message = match user_prefix {
        Some(prefix) =>
            format!(
                "\x1b[34mUX interaction by user\x1b[0m {} - {}: \x1b[33m{}\x1b[0m",
                prefix,
                label,
                value
            ),
        None => format!("{}: \x1b[33m{}\x1b[0m", label, value),
    };

    match level {
        log::LevelFilter::Error =>
            log::error!(target: crate::USERINTERFACE_LOGGER_TARGET, "request_id={} {}", request_id, message),
        log::LevelFilter::Warn =>
            log::warn!(target: crate::USERINTERFACE_LOGGER_TARGET, "request_id={} {}", request_id, message),
        log::LevelFilter::Info =>
            log::info!(target: crate::USERINTERFACE_LOGGER_TARGET, "request_id={} {}", request_id, message),
        log::LevelFilter::Debug =>
            log::debug!(target: crate::USERINTERFACE_LOGGER_TARGET, "request_id={} {}", request_id, message),
        log::LevelFilter::Trace =>
            log::trace!(target: crate::USERINTERFACE_LOGGER_TARGET, "request_id={} {}", request_id, message),
        log::LevelFilter::Off => {}
    }
}

fn persist_log_from_ui(
    message: Json<LogFromUx>,
    user_prefix: Option<String>,
    request_id: uuid::Uuid
) -> Result<(), NetworkResponse> {
    let log_objects = message.into_inner();

    let Some(level) = resolve_log_level(&log_objects.logLevel) else {
        log_invalid_level(&log_objects.logLevel, request_id);
        return Ok(());
    };

    if let Some(action) = log_objects.action.as_ref() {
        log_ux_part(level, "Action", action, user_prefix.as_deref(), request_id);
    }
    if let Some(element) = log_objects.element.as_ref() {
        log_ux_part(level, "Element", element, user_prefix.as_deref(), request_id);
    }
    if let Some(message) = log_objects.message.as_ref() {
        log_ux_part(level, "Message", message, user_prefix.as_deref(), request_id);
    }
    if let Some(log_object) = log_objects.logObject.as_ref() {
        log_ux_part(level, "Object", &log_object.to_string(), user_prefix.as_deref(), request_id);
    }

    Ok(())
}

#[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
fn create_oidc_state() -> Result<String, NetworkResponse> {
    let mut bytes = [0u8; 32];
    let mut random = rand::rngs::OsRng;
    random
        .try_fill_bytes(&mut bytes)
        .map_err(|error| {
            NetworkResponse::InternalServerError(format!("Unable to create OAuth state: {error}"))
        })?;

    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

fn constant_time_equal(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }

    left
        .as_bytes()
        .iter()
        .zip(right.as_bytes())
        .fold(0u8, |difference, (a, b)| difference | (a ^ b)) == 0
}

fn is_domain_plugin_catalog_manifest(manifest: &PluginManifest) -> bool {
    manifest.kind == PluginKind::Domain && !manifest.endpoints.is_empty()
}

fn active_domain_api_readiness_state(
    plugin_host: &PluginHostInstance
) -> (String, Vec<String>, Vec<String>, Vec<String>) {
    let snapshot = plugin_host.active_domain_api_snapshot();
    let active_api_endpoints = snapshot
        .endpoints()
        .iter()
        .map(|endpoint| format!("{} {} [{}]", endpoint.method, endpoint.path, endpoint.plugin_name))
        .collect::<Vec<_>>();
    let missing_route_registrations = snapshot
        .missing_registrations()
        .iter()
        .map(|endpoint| format!("{} {} [{}]", endpoint.method, endpoint.path, endpoint.plugin_name))
        .collect::<Vec<_>>();
    let unhealthy_domain_plugins = snapshot
        .plugin_names()
        .iter()
        .filter_map(|required| {
            match plugin_host.plugin_health_by_name(required) {
                Some(snapshot) if snapshot.state == PluginHealthState::Ready => None,
                // An active API endpoint without a healthy runtime owner is not ready.
                Some(_) | None => Some(required.clone()),
            }
        })
        .collect::<Vec<_>>();

    // Keep readiness fail-closed when no Domain API plugin has been activated. The old fixed
    // endpoint list also made an empty API registry unready; this preserves that operational
    // guarantee without hard-coding individual plugin routes.
    let api_registry = (
        if snapshot.is_empty() {
            "empty"
        } else if !missing_route_registrations.is_empty() {
            "inconsistent"
        } else {
            "ok"
        }
    ).to_owned();

    (api_registry, active_api_endpoints, missing_route_registrations, unhealthy_domain_plugins)
}

/// Checks only the API/plugin composition needed to start serving HTTP.
/// Database connectivity is deliberately excluded: in container environments the API process
/// must be able to start before the database container is ready. `/readyz` remains the source of
/// truth for traffic readiness and performs the live database probe.
pub(crate) fn build_startup_readiness_report(
    plugin_host: &PluginHostInstance
) -> (Status, Json<ReadinessResponse>) {
    let (
        api_registry,
        active_api_endpoints,
        missing_route_registrations,
        unhealthy_domain_plugins,
    ) = active_domain_api_readiness_state(plugin_host);
    let ready =
        api_registry == "ok" &&
        missing_route_registrations.is_empty() &&
        unhealthy_domain_plugins.is_empty();
    let response = ReadinessResponse {
        status: (if ready { "ready" } else { "not_ready" }).to_owned(),
        api_registry,
        active_api_endpoints,
        missing_required_api_endpoints: missing_route_registrations,
        unhealthy_required_api_plugins: unhealthy_domain_plugins,
        database: "deferred".to_owned(),
    };

    if ready {
        (Status::Ok, Json(response))
    } else {
        (Status::ServiceUnavailable, Json(response))
    }
}

/// Full runtime readiness includes a live database connectivity probe. It is used by `/readyz`,
/// not as a process-start gate, so a temporary database startup delay does not terminate the API.
pub(crate) fn build_readiness_report(
    plugin_host: &PluginHostInstance,
    request_id: uuid::Uuid
) -> (Status, Json<ReadinessResponse>) {
    let (
        api_registry,
        active_api_endpoints,
        missing_route_registrations,
        unhealthy_domain_plugins,
    ) = active_domain_api_readiness_state(plugin_host);

    let database = if
        api_registry == "ok" &&
        missing_route_registrations.is_empty() &&
        unhealthy_domain_plugins.is_empty()
    {
        match plugin_host.check_database_readiness() {
            Ok(()) => "ok".to_owned(),
            Err(error) => {
                log::warn!(
                    target: crate::LOGGER_TARGET,
                    "READINESS_DATABASE_PROBE_FAILED request_id={} error={}",
                    request_id,
                    error
                );
                "unavailable".to_owned()
            }
        }
    } else {
        "not_checked".to_owned()
    };

    let ready =
        api_registry == "ok" &&
        missing_route_registrations.is_empty() &&
        unhealthy_domain_plugins.is_empty() &&
        database == "ok";
    let response = ReadinessResponse {
        status: (if ready { "ready" } else { "not_ready" }).to_owned(),
        api_registry,
        active_api_endpoints,
        missing_required_api_endpoints: missing_route_registrations,
        unhealthy_required_api_plugins: unhealthy_domain_plugins,
        database,
    };

    if ready {
        (Status::Ok, Json(response))
    } else {
        (Status::ServiceUnavailable, Json(response))
    }
}

/// Authenticated, session-scoped Server-Sent Events stream. The event hub remains transport
/// neutral; this route only adapts its replay/live subscription to the browser SSE protocol.
#[derive(Debug)]
pub struct EventStreamRequest {
    last_event_id: Option<String>,
}

#[rocket::async_trait]
impl<'r> rocket::request::FromRequest<'r> for EventStreamRequest {
    type Error = std::convert::Infallible;

    async fn from_request(
        request: &'r rocket::Request<'_>
    ) -> rocket::request::Outcome<Self, Self::Error> {
        rocket::request::Outcome::Success(Self {
            last_event_id: request.headers().get_one("Last-Event-ID").map(str::to_owned),
        })
    }
}

#[openapi(skip = true)]
#[get("/events")]
pub fn events(
    authenticated_user: &AuthenticateToken,
    request: EventStreamRequest,
    state: &State<AppState>
) -> EventStream![] {
    let last_event_id = request.last_event_id.as_deref();
    let subscription = state
        .event_hub()
        .subscribe(&authenticated_user.user_id, &authenticated_user.session_key, last_event_id);
    let stream_state = EventStreamState::new(subscription, state.event_hub().clone());
    let stream = rocket::futures::stream::unfold(stream_state, |mut state| async move {
        let event = next_sse_event(&mut state).await?;
        Some((event, state))
    });

    EventStream::from(stream).heartbeat(Duration::from_secs(20))
}

struct EventStreamState {
    event_hub: BackendEventHub,
    replay: std::collections::VecDeque<BackendEvent>,
    history_gap_pending: bool,
    checkpoint_id: String,
    checkpoint_pending: bool,
    receiver: rocket::tokio::sync::broadcast::Receiver<std::sync::Arc<crate::ApiHelper::BackendEventHub::PublishedEvent>>,
    shutdown: rocket::tokio::sync::watch::Receiver<bool>,
    session_closed: rocket::tokio::sync::watch::Receiver<bool>,
    connection_deadline: rocket::tokio::time::Instant,
    user_id: String,
    session_id: String,
    watermark: u64,
    connected_comment_pending: bool,
    finished: bool,
}

impl EventStreamState {
    fn new(subscription: EventSubscription, event_hub: BackendEventHub) -> Self {
        let history_gap = subscription.history_gap;
        Self {
            event_hub,
            replay: subscription.replay.into(),
            history_gap_pending: history_gap,
            checkpoint_id: subscription.checkpoint_id,
            checkpoint_pending: !history_gap,
            receiver: subscription.receiver,
            shutdown: subscription.shutdown,
            session_closed: subscription.session_closed,
            connection_deadline: rocket::tokio::time::Instant::now() + Duration::from_secs(5 * 60),
            user_id: subscription.user_id,
            session_id: subscription.session_id,
            watermark: subscription.watermark,
            connected_comment_pending: true,
            finished: false,
        }
    }
}

async fn next_sse_event(state: &mut EventStreamState) -> Option<Event> {
    if state.finished {
        return None;
    }
    if *state.shutdown.borrow() {
        state.finished = true;
        return Some(Event::data(r#"{"reason":"server_shutdown"}"#).event("server_shutdown"));
    }
    if *state.session_closed.borrow() {
        state.finished = true;
        return Some(Event::data(r#"{"reason":"session_closed"}"#).event("session_closed"));
    }
    if state.connected_comment_pending {
        state.connected_comment_pending = false;
        return Some(Event::comment("EZF event stream connected"));
    }
    if state.history_gap_pending {
        state.history_gap_pending = false;
        state.checkpoint_pending = false;
        return Some(
            resync_required_event(
                "event_history_unavailable",
                None,
                Some(state.checkpoint_id.clone())
            )
        );
    }
    if let Some(event) = state.replay.pop_front() {
        return Some(backend_event_to_sse(event));
    }
    if state.checkpoint_pending {
        state.checkpoint_pending = false;
        let payload = serde_json::json!({"cursor": &state.checkpoint_id});
        return Some(Event::json(&payload).event("stream.ready").id(state.checkpoint_id.clone()));
    }

    match
        next_event_stream_action(
            &mut state.receiver,
            &mut state.shutdown,
            &mut state.session_closed,
            state.connection_deadline,
            &state.user_id,
            &state.session_id,
            &mut state.watermark
        ).await
    {
        EventStreamAction::Event(event) => Some(backend_event_to_sse(event)),
        EventStreamAction::Lagged(count) => {
            let (cursor, sequence) = state.event_hub.current_cursor();
            state.watermark = state.watermark.max(sequence);
            Some(resync_required_event("receiver_lagged", Some(count), Some(cursor)))
        }
        EventStreamAction::Shutdown => {
            state.finished = true;
            Some(Event::data(r#"{"reason":"server_shutdown"}"#).event("server_shutdown"))
        }
        EventStreamAction::SessionClosed => {
            state.finished = true;
            Some(Event::data(r#"{"reason":"session_closed"}"#).event("session_closed"))
        }
        EventStreamAction::Rotate => {
            // Closing the stream makes EventSource reconnect; the request guard then revalidates
            // the cookie and refreshes/rejects the session before another long-lived stream opens.
            state.finished = true;
            Some(Event::comment("reconnect to revalidate session"))
        }
        EventStreamAction::Closed => {
            state.finished = true;
            None
        }
    }
}

fn backend_event_to_sse(event: BackendEvent) -> Event {
    let event_type = event.event_type.clone();
    let event_id = event.id.clone();
    Event::json(&event).event(event_type).id(event_id)
}

fn resync_required_event(reason: &str, dropped: Option<u64>, cursor: Option<String>) -> Event {
    let payload =
        serde_json::json!({
        "reason": reason,
        "dropped": dropped,
        "cursor": cursor.as_deref(),
    });
    let event = Event::json(&payload).event("resync_required");
    match cursor {
        Some(cursor) => event.id(cursor),
        None => event,
    }
}

enum EventStreamAction {
    Event(BackendEvent),
    Lagged(u64),
    Shutdown,
    SessionClosed,
    Rotate,
    Closed,
}

async fn next_event_stream_action(
    receiver: &mut rocket::tokio::sync::broadcast::Receiver<std::sync::Arc<crate::ApiHelper::BackendEventHub::PublishedEvent>>,
    shutdown: &mut rocket::tokio::sync::watch::Receiver<bool>,
    session_closed: &mut rocket::tokio::sync::watch::Receiver<bool>,
    connection_deadline: rocket::tokio::time::Instant,
    user_id: &str,
    session_id: &str,
    watermark: &mut u64
) -> EventStreamAction {
    loop {
        rocket::tokio::select! {
            received = BackendEventHub::receive_for_identity(receiver, user_id, session_id, watermark) => {
                return match received {
                    EventReceive::Event(event) => EventStreamAction::Event(event),
                    EventReceive::Lagged(count) => EventStreamAction::Lagged(count),
                    EventReceive::Closed => EventStreamAction::Closed,
                };
            }
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    return EventStreamAction::Shutdown;
                }
            }
            changed = session_closed.changed() => {
                if changed.is_err() || *session_closed.borrow() {
                    return EventStreamAction::SessionClosed;
                }
            }
            _ = rocket::tokio::time::sleep_until(connection_deadline) => {
                return EventStreamAction::Rotate;
            }
        }
    }
}

#[openapi(skip = true)]
#[get("/healthz")]
pub fn healthz() -> &'static str {
    "ok"
}

#[openapi(skip = true)]
#[get("/readyz")]
pub async fn readyz(
    state: &State<AppState>,
    correlation: RequestCorrelationId
) -> (Status, Json<ReadinessResponse>) {
    if state.is_shutting_down() {
        return (
            Status::ServiceUnavailable,
            Json(ReadinessResponse {
                status: "shutting_down".to_owned(),
                api_registry: "not_checked".to_owned(),
                active_api_endpoints: Vec::new(),
                missing_required_api_endpoints: Vec::new(),
                unhealthy_required_api_plugins: Vec::new(),
                database: "not_checked".to_owned(),
            }),
        );
    }

    let plugin_host = std::sync::Arc::clone(state.plugin_host());
    let request_id = correlation.0;
    let report = rocket::tokio::task::spawn_blocking(move ||
        build_readiness_report(plugin_host.as_ref(), request_id)
    ).await;
    match report {
        Ok(response) => response,
        Err(error) => {
            log::error!(
                target: crate::LOGGER_TARGET,
                "READINESS_WORKER_FAILED request_id={} error={}",
                request_id,
                error
            );
            (
                Status::ServiceUnavailable,
                Json(ReadinessResponse {
                    status: "not_ready".to_owned(),
                    api_registry: "unavailable".to_owned(),
                    active_api_endpoints: Vec::new(),
                    missing_required_api_endpoints: Vec::new(),
                    unhealthy_required_api_plugins: Vec::new(),
                    database: "unavailable".to_owned(),
                }),
            )
        }
    }
}

#[function_name::named]
#[openapi(skip = true)]
#[get("/pluginCatalog")]
pub fn getPluginCatalog(
    state: &State<AppState>,
    token: Result<AuthorizeToken<'_>, NetworkResponse>
) -> Result<Json<Vec<PluginManifest>>, NetworkResponse> {
    let authorized = token?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &authorized.user, authorized.request_id);

    let manifests = state.plugin_host().plugin_manifests();
    Ok(Json(manifests.into_iter().filter(is_domain_plugin_catalog_manifest).collect()))
}

#[options("/<_..>")]
pub fn all_options() {}

#[get("/index.css")]
pub fn swagger_index_css() -> RawCss<&'static str> {
    RawCss(include_str!("../../../swagger_assets/swagger-index.css"))
}

#[get("/swagger-initializer.js")]
pub fn swagger_initializer() -> RawJavaScript<&'static str> {
    RawJavaScript(include_str!("../../../swagger_assets/swagger-initializer.js"))
}

#[function_name::named]
#[get("/version")]
pub fn getVersion(state: &State<AppState>) -> String {
    state.backend_version().to_owned()
}

#[openapi(skip = true)]
#[get("/getLoginUrl")]
pub fn getLoginUrl(state: &State<AppState>) -> Json<String> {
    Json(
        crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper
            ::loginurl(state.config())
            .to_string()
    )
}

#[function_name::named]
#[get("/getLogoutUrl")]
pub fn getLogoutUrl(
    state: &State<AppState>,
    token: Result<AuthorizeToken<'_>, NetworkResponse>
) -> Result<Json<String>, NetworkResponse> {
    let authorized = token?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &authorized.user, authorized.request_id);

    // A synthetic component-test session has no identity-provider session to terminate. Return
    // directly to the configured frontend instead of navigating Selenium to Keycloak/LDAP.
    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    if authorized.user.component_test_session {
        return Ok(Json(state.config().redirectafterlogin.clone()));
    }

    Ok(
        Json(
            crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper
                ::logouturl(state.config())
                .to_string()
        )
    )
}

#[function_name::named]
#[get("/getlogout")]
pub fn getLogout(
    state: &State<AppState>,
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    cookies: &rocket::http::CookieJar<'_>
) -> Result<(), NetworkResponse> {
    let authorized = token?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &authorized.user, authorized.request_id);

    let session_token = cookies.get(SID_TOKEN).map(|cookie| cookie.value().to_owned());
    if state.auth().logout(session_token.as_deref()) {
        let user_label = format!(
            "\x1b[31m{} ({} {})\x1b[0m",
            authorized.user.username,
            authorized.user.given_name,
            authorized.user.family_name
        );
        log::info!(
            target: crate::LOGGER_TARGET,
            "USER_LOGOUT_COMPLETED request_id={} user={}",
            authorized.request_id,
            user_label
        );
    }
    cookies.add(state.cookie_policy().removal_cookie());
    Ok(())
}

#[get("/logout")]
pub fn logout(state: &State<AppState>) -> Redirector {
    Redirector::to(state.config().redirectafterlogin.clone())
}

#[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
#[get("/login")]
pub(crate) async fn login(
    state: &State<AppState>,
    cookies: &rocket::http::CookieJar<'_>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let oauth_state = create_oidc_state()?;
    cookies.add_private(state.cookie_policy().oidc_state_cookie(&oauth_state));

    let config = state.config();
    let mut auth_url = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::authurl(config);
    auth_url
        .query_pairs_mut()
        .append_pair("client_id", &config.oiclientid)
        .append_pair("redirect_uri", &config.oiredirectendpoint)
        .append_pair("response_type", "code")
        .append_pair("scope", "openid email profile")
        .append_pair("state", &oauth_state)
        .append_pair("response_mode", "query")
        .append_pair("prompt", "login");

    if let Some(preferred_idp) = config.preferredidp.as_ref() {
        auth_url.query_pairs_mut().append_pair("kc_idp_hint", preferred_idp);
    }

    Ok(rocket::response::Redirect::to(auth_url.to_string()))
}

#[get("/redirect?<query..>")]
pub async fn redirect(
    query: RedirectQuery,
    state: &State<AppState>,
    cookies: &rocket::http::CookieJar<'_>,
    correlation: RequestCorrelationId
) -> Result<Redirector, NetworkResponse> {
    if let Some(error) = query.error {
        return Err(
            NetworkResponse::BadRequest(
                format!("Keycloak error: {}, description: {:?}", error, query.error_description)
            )
        );
    }

    let returned_state = query.state.ok_or_else(||
        NetworkResponse::BadRequest("Missing OAuth state".to_owned())
    )?;
    let expected_state = cookies
        .get_private("OIDC_STATE")
        .map(|cookie| cookie.value().to_owned())
        .ok_or_else(|| {
            NetworkResponse::Unauthorized("Missing or expired OAuth state cookie".to_owned())
        })?;

    cookies.remove_private(state.cookie_policy().oidc_state_removal_cookie());

    if !constant_time_equal(&returned_state, &expected_state) {
        return Err(NetworkResponse::Unauthorized("OAuth state validation failed".to_owned()));
    }

    let code = query.code.ok_or_else(|| {
        NetworkResponse::BadRequest(
            "Missing authorization code. Expected /redirect?code=...".to_owned()
        )
    })?;

    let config = state.config();
    let path = state.deployment_path();
    let tokens = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::exchange_code_for_tokens(
        config,
        &path,
        &code,
        &config.oiclientid,
        &config.oiclientsecret,
        &config.oiredirectendpoint,
        crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::kctokenurl(config).as_str(),
        correlation.0
    ).await?;

    if tokens.access_token.trim().is_empty() {
        return Err(
            NetworkResponse::Unauthorized("OIDC provider returned an empty access token".to_owned())
        );
    }

    let mut given_name = "<first name>".to_owned();
    let mut family_name = "<last name>".to_owned();
    let cookie = state
        .auth()
        .authenticate(
            state.user_service(),
            &path,
            &tokens.access_token,
            tokens.id_token.as_ref(),
            tokens.refresh_token.as_ref(),
            Some(tokens.expires_in),
            tokens.refresh_expires_in,
            &mut given_name,
            &mut family_name,
            correlation.0
        ).await?;

    cookies.add(cookie);
    Ok(Redirector::to(config.redirectafterlogin.clone()))
}

#[get("/isAuthenticated")]
pub async fn isAuthenticated(
    token: Result<&AuthenticateToken, AuthError>
) -> Result<Json<AuthenticationResponse>, NetworkResponse> {
    let authenticated = token.map_err(|_| {
        NetworkResponse::Unauthorized("Authentication failed".to_string())
    })?;

    let response = AuthenticationResponse {
        authenticated: !authenticated.user_id.is_empty(),
        user: format!(
            "{} ({} {})",
            authenticated.username,
            authenticated.given_name,
            authenticated.family_name
        ),
    };

    Ok(Json(response))
}

#[function_name::named]
#[openapi(tag = "Core functionality")]
#[post("/persistLogFromUi", format = "json", data = "<message>")]
pub fn persistLogFromUi(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    message: Json<LogFromUx>
) -> Result<(), NetworkResponse> {
    let authorized = token?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &authorized.user, authorized.request_id);

    let user_prefix = format!(
        "\x1b[31m{} ({} {})\x1b[0m",
        authorized.user.username,
        authorized.user.given_name,
        authorized.user.family_name
    );
    persist_log_from_ui(message, Some(user_prefix), authorized.request_id)
}

#[cfg(test)]
mod plugin_catalog_filter_tests {
    use crate::RestApi::StaticApi::build_startup_readiness_report;

    use super::is_domain_plugin_catalog_manifest;
    use PluginContracts::ApiContract::{ PluginEndpointDescriptor, PluginKind, PluginManifest };
    use rocket::http::Status;

    #[test]
    fn domain_catalog_includes_only_domain_plugins_with_endpoints() {
        let mut domain_with_endpoint = PluginManifest::new(
            "DomainApi",
            "1.0.0",
            PluginKind::Domain
        );
        domain_with_endpoint.endpoints.push(PluginEndpointDescriptor::get("list", "/list"));

        let domain_without_endpoints = PluginManifest::new(
            "DomainLibrary",
            "1.0.0",
            PluginKind::Domain
        );

        let mut data_source_with_endpoint = PluginManifest::new(
            "Database",
            "1.0.0",
            PluginKind::DataSource
        );
        data_source_with_endpoint.endpoints.push(PluginEndpointDescriptor::get("query", "/query"));

        assert!(is_domain_plugin_catalog_manifest(&domain_with_endpoint));
        assert!(!is_domain_plugin_catalog_manifest(&domain_without_endpoints));
        assert!(!is_domain_plugin_catalog_manifest(&data_source_with_endpoint));
    }

    #[test]
    fn startup_readiness_fails_closed_without_active_domain_api_endpoints() {
        use PluginHost::PluginHostInstance::{ PluginHostConfig, PluginHostInstance };

        let plugin_host = PluginHostInstance::new(PluginHostConfig::default());
        let (status, response) = build_startup_readiness_report(&plugin_host);
        let response = response.into_inner();

        assert_eq!(status, Status::ServiceUnavailable);
        assert_eq!(response.api_registry, "empty");
        assert!(response.active_api_endpoints.is_empty());
    }
}
