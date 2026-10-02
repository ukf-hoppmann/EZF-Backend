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
use std::process::Command;
use crate::ApiHelper::{
    ApiCalls::{ processGetPatientCount, processGetPatientList, processPersistPatient },
    EntityWrapper::WrapupPatient::WrapupPatient,
    RequestGuards::NetworkResponse::NetworkResponse,
};
use Common::{ Helper::Functions::getHomeDir, Logging::Logger::Log };
use Entities::Data::{ Error::ErrorData, PatientCore::PatientCore };
use UseCases::PatientManager::Application::service::PatientManagerService;
use rocket::State;
use Infrastructure::MainSetup::MainConfigFactory;
use rocket::serde::json::Json;
use super::{ query, response };
use crate::RestApi::LogFromUx;

use crate::ApiHelper::RequestGuards::AuthorizeToken::AuthorizeToken;
use crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken;
use crate::ApiHelper::RequestGuards::AuthError;
use crate::{ ApiHelper::RequestGuards::{ Redirector::Redirector } };
use crate::RestApi::auth::authenticated_user_id;
use rocket::response::content::{ RawCss, RawJavaScript };
use rocket::{ get, options, post };
use base64::Engine;
use rand::TryRngCore;
use rocket::http::{ Cookie, SameSite, Status };
use rocket::form::FromForm;
use rocket_okapi::openapi;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Clone, rocket::form::FromForm, JsonSchema)]
pub struct OidcConfig {
    pub keycloak_base: String,
    pub realm: String,
    pub client_id: String,
    pub redirect_uri: String,
}

#[derive(Debug, FromForm)]
pub struct RedirectQuery {
    pub state: Option<String>,
    pub session_state: Option<String>,
    pub iss: Option<String>,
    pub code: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

const OIDC_STATE_COOKIE: &str = "OIDC_STATE";

fn log_query(message: &str, query: &str) {
    Log::Dump(message, Common::Logging::LogConstants::LOGGERDEF, log::LevelFilter::Debug, &[query]);
}

fn read_backend_version() -> Result<String, NetworkResponse> {
    let main_config = MainConfigFactory::get_config();
    let backend_service = format!("{}{}BackendSrv", getHomeDir(), main_config.servicelocation);

    let output = Command::new(backend_service)
        .arg("-V")
        .output()
        .map_err(|e| {
            NetworkResponse::BadRequest(format!("Failed to execute backend service: {}", e))
        })?;

    String::from_utf8(output.stdout).map_err(|e| {
        NetworkResponse::BadRequest(format!("Backend version output is not valid UTF-8: {}", e))
    })
}

fn get_table_row_count(
    patient_manager: &PatientManagerService,
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<u32>>, NetworkResponse> {
    if let Some(query_text) = query_value.as_ref() {
        query::table_validation(query_text)?;
        log_query("Table row count parameter setting: {}", query_text);
    }

    Ok(
        response::json_optional(
            processGetPatientCount(patient_manager, user_ident, query_value.as_ref())
        )
    )
}

fn get_patient_list(
    patient_manager: &PatientManagerService,
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    if let Some(query_text) = query_value.as_ref() {
        query::table_validation(query_text)?;
        log_query("Patient list parameter setting: {}", query_text);
    }

    Ok(
        response::json_optional(
            processGetPatientList(patient_manager, user_ident, query_value.as_ref())
        )
    )
}

fn persist_patient(
    patient_manager: &PatientManagerService,
    user_ident: &str,
    patient: Json<WrapupPatient>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let data = patient.into_inner();
    let result = processPersistPatient(patient_manager, user_ident, data.isNew, data.patient);

    Ok(response::persist_error(result))
}

fn resolve_log_level(log_level: &str) -> Option<log::LevelFilter> {
    match Log::GetLevel(&log_level.to_lowercase()) {
        Some(log::LevelFilter::Off) | None => None,
        Some(level) => Some(level),
    }
}

fn log_invalid_level(log_level: &str) {
    Log::Dump(
        "{}",
        Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
        log::LevelFilter::Error,
        &[&format!("Wrong log level: {}", log_level)]
    );
}

fn log_ux_part(level: log::LevelFilter, label: &str, value: &str, user_prefix: Option<&str>) {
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

    Log::Dump("{}", Common::Logging::LogConstants::USERINTERFACELOGGERDEF, level, &[&message]);
}

fn persist_log_from_ui(
    message: Json<LogFromUx>,
    user_prefix: Option<String>
) -> Result<(), NetworkResponse> {
    let log_objects = message.into_inner();

    let Some(level) = resolve_log_level(&log_objects.logLevel) else {
        log_invalid_level(&log_objects.logLevel);
        return Ok(());
    };

    if let Some(action) = log_objects.action.as_ref() {
        log_ux_part(level, "Action", action, user_prefix.as_deref());
    }
    if let Some(element) = log_objects.element.as_ref() {
        log_ux_part(level, "Element", element, user_prefix.as_deref());
    }
    if let Some(message) = log_objects.message.as_ref() {
        log_ux_part(level, "Message", message, user_prefix.as_deref());
    }
    if let Some(log_object) = log_objects.logObject.as_ref() {
        log_ux_part(level, "Object", &log_object.to_string(), user_prefix.as_deref());
    }

    Ok(())
}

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

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReadinessResponse {
    pub status: String,
    pub missing_required_plugins: Vec<String>,
    pub unhealthy_required_plugins: Vec<String>,
    pub database: String,
}

#[openapi(skip = true)]
#[get("/healthz")]
pub fn healthz() -> &'static str {
    "ok"
}

/// Returns HTTP 200 only when all API-required plugins are loaded and healthy and the
/// configured database capability responds to a read-only connectivity probe.
/// This endpoint is intentionally unauthenticated so an orchestrator can use
/// it as a readiness gate. Failure details are logged server-side rather than
/// exposing database connection information to the caller.
#[openapi(skip = true)]
#[get("/readyz")]
pub fn readyz() -> (Status, Json<ReadinessResponse>) {
    let loaded_plugins = PluginHost::Factory::loaded_plugin_names();
    let missing_required_plugins = crate::ApiHelper::ApiStartUp::REQUIRED_API_PLUGINS
        .iter()
        .filter(|required| {
            !loaded_plugins.iter().any(|loaded| loaded.eq_ignore_ascii_case(required))
        })
        .map(|required| (*required).to_owned())
        .collect::<Vec<_>>();
    let unhealthy_required_plugins = crate::ApiHelper::ApiStartUp::REQUIRED_API_PLUGINS
        .iter()
        .filter_map(|required| {
            let snapshot = PluginHost::Factory::plugin_health_by_name(required)?;
            (snapshot.state != PluginHost::Factory::PluginHealthState::Ready).then(||
                (*required).to_owned()
            )
        })
        .collect::<Vec<_>>();

    let database = if missing_required_plugins.is_empty() && unhealthy_required_plugins.is_empty() {
        match Infrastructure::Datasource::DatabaseExecutor::test_connection() {
            Ok(()) => "ok".to_owned(),
            Err(error) => {
                Log::Dump(
                    "Readiness database probe failed: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Warn,
                    &[&error]
                );
                "unavailable".to_owned()
            }
        }
    } else {
        "not_checked".to_owned()
    };

    let ready =
        missing_required_plugins.is_empty() &&
        unhealthy_required_plugins.is_empty() &&
        database == "ok";
    let response = ReadinessResponse {
        status: (if ready { "ready" } else { "not_ready" }).to_owned(),
        missing_required_plugins,
        unhealthy_required_plugins,
        database,
    };

    if ready {
        (Status::Ok, Json(response))
    } else {
        (Status::ServiceUnavailable, Json(response))
    }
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
pub fn getVersion() -> Result<String, NetworkResponse> {
    read_backend_version()
}

#[openapi(skip = true)]
#[get("/getLoginUrl")]
pub fn getLoginUrl() -> Json<String> {
    Json(crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::loginurl().to_string())
}

#[function_name::named]
#[get("/getLogoutUrl")]
pub fn getLogoutUrl(
    token: Result<AuthorizeToken<'_>, NetworkResponse>
) -> Result<Json<String>, NetworkResponse> {
    let _ = crate::RestApi::auth::authenticated_user_id(token.as_ref(), function_name!())?;
    Ok(Json(crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::logouturl().to_string()))
}

#[function_name::named]
#[get("/getlogout")]
pub fn getLogout(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    cookies: &rocket::http::CookieJar<'_>
) -> Result<(), NetworkResponse> {
    let authorized = token?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &authorized.user);

    if
        crate::ApiHelper::RequestGuards::AuthenticateManager::AuthenticateTokenFactory::Logout(
            cookies
        )
    {
        Common::Logging::Logger::Log::Dump(
            "Authorized user {} logged out successfully.",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[
                &format!(
                    "\x1b[31m{} ({} {})\x1b[0m",
                    authorized.user.username,
                    authorized.user.given_name,
                    authorized.user.family_name
                ),
            ]
        );
    }

    Ok(())
}

#[get("/logout")]
pub fn logout() -> Redirector {
    Redirector::to(MainConfigFactory::get_config().redirectafterlogin)
}

#[get("/login")]
pub(crate) async fn login(
    cfg: &rocket::State<OidcConfig>,
    cookies: &rocket::http::CookieJar<'_>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let state = create_oidc_state()?;
    let main_config = MainConfigFactory::get_config();
    let state_cookie = Cookie::build(Cookie::new(OIDC_STATE_COOKIE, state.clone()))
        .path("/")
        .same_site(SameSite::Lax)
        .secure(main_config.secureCookie)
        .http_only(true)
        .max_age(rocket::time::Duration::minutes(10))
        .build();
    cookies.add_private(state_cookie);

    let mut auth_url = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::authurl();
    auth_url
        .query_pairs_mut()
        .append_pair("client_id", &cfg.client_id)
        .append_pair("redirect_uri", &cfg.redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", "openid email profile")
        .append_pair("state", &state)
        .append_pair("response_mode", "query")
        .append_pair("prompt", "login");

    if let Some(preferred_idp) = main_config.preferredidp.as_ref() {
        auth_url.query_pairs_mut().append_pair("kc_idp_hint", preferred_idp);
    }

    Ok(rocket::response::Redirect::to(auth_url.to_string()))
}

#[get("/redirect?<query..>")]
pub async fn redirect(
    query: RedirectQuery,
    cfg: &rocket::State<OidcConfig>,
    patient_manager: &State<PatientManagerService>,
    cookies: &rocket::http::CookieJar<'_>
) -> Result<Redirector, NetworkResponse> {
    if let Some(error) = query.error {
        return Err(
            NetworkResponse::BadRequest(
                format!("Keycloak error: {}, description: {:?}", error, query.error_description)
            )
        );
    }

    let returned_state = query.state.ok_or_else(|| {
        NetworkResponse::BadRequest("Missing OAuth state".to_string())
    })?;

    let expected_state = cookies
        .get_private(OIDC_STATE_COOKIE)
        .map(|cookie| cookie.value().to_string())
        .ok_or_else(|| {
            NetworkResponse::Unauthorized("Missing or expired OAuth state cookie".to_string())
        })?;

    cookies.remove_private(Cookie::build(Cookie::new(OIDC_STATE_COOKIE, "")).path("/").build());

    if !constant_time_equal(&returned_state, &expected_state) {
        return Err(NetworkResponse::Unauthorized("OAuth state validation failed".to_string()));
    }

    let code = query.code.ok_or_else(|| {
        NetworkResponse::BadRequest(
            "Missing authorization code. Expected /redirect?code=...".to_string()
        )
    })?;

    let main_config = MainConfigFactory::get_config();

    let mut path = std::path::PathBuf::from(Common::Helper::Functions::getHomeDir());
    path.push(main_config.deploymentlocation.clone());

    let tokens = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::exchange_code_for_tokens(
        &path,
        &code,
        &cfg.client_id,
        &main_config.oiclientsecret,
        &main_config.oiredirectendpoint,
        crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::kctokenurl().as_str()
    ).await?;

    if tokens.access_token.trim().is_empty() {
        return Err(
            NetworkResponse::Unauthorized(
                "OIDC provider returned an empty access token".to_string()
            )
        );
    }

    let mut given_name = "<first name>".to_string();
    let mut family_name = "<last name>".to_string();

    let cookie =
        crate::ApiHelper::RequestGuards::AuthenticateManager::AuthenticateTokenFactory::Authenticate(
            patient_manager.inner(),
            &path,
            &tokens.access_token,
            tokens.id_token.as_ref(),
            tokens.refresh_token.as_ref(),
            Some(tokens.expires_in),
            tokens.refresh_expires_in,
            &mut given_name,
            &mut family_name
        ).await?;

    cookies.add(cookie);
    Ok(Redirector::to(main_config.redirectafterlogin))
}

#[get("/isAuthenticated")]
pub async fn isAuthenticated(
    token: Result<&AuthenticateToken, AuthError>
) -> Result<Json<bool>, NetworkResponse> {
    let authenticated = token.map_err(|_| {
        NetworkResponse::Unauthorized("Authentication failed".to_string())
    })?;
    let result = if !authenticated.user_id.is_empty() {
        Ok(Json(true))
    } else {
        Err(NetworkResponse::Unauthorized("User is not authenticated".to_string()))
    };

    result
}

#[function_name::named]
#[openapi(tag = "Master data")]
#[get("/getTableRowCount?<query..>")]
pub fn getTableRowCount(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    patient_manager: &State<PatientManagerService>,
    query: Option<String>
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let user_id = authenticated_user_id(token.as_ref(), function_name!())?;
    get_table_row_count(patient_manager.inner(), &user_id, query)
}

#[function_name::named]
#[openapi(tag = "Master data")]
#[get("/getPatientList?<query>")]
pub fn getPatientList(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    patient_manager: &State<PatientManagerService>,
    query: Option<String>
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let user_id = authenticated_user_id(token.as_ref(), function_name!())?;
    get_patient_list(patient_manager.inner(), &user_id, query)
}

#[function_name::named]
#[openapi(tag = "Master data")]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    patient_manager: &State<PatientManagerService>,
    patient: Json<WrapupPatient>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let user_id = authenticated_user_id(token.as_ref(), function_name!())?;
    persist_patient(patient_manager.inner(), &user_id, patient)
}

#[function_name::named]
#[openapi(tag = "Master data")]
#[post("/persistLogFromUi", format = "json", data = "<message>")]
pub fn persistLogFromUi(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    message: Json<LogFromUx>
) -> Result<(), NetworkResponse> {
    let authorized = token?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &authorized.user);

    let user_prefix = format!(
        "\x1b[31m{} ({} {})\x1b[0m",
        authorized.user.username,
        authorized.user.given_name,
        authorized.user.family_name
    );
    persist_log_from_ui(message, Some(user_prefix))
}
