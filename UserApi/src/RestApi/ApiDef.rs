//! REST API route definitions for authentication, authorization, redirects, and core patient-related endpoints.
//!
//! This module contains:
//! - OIDC login/redirect flow helpers and routes
//! - token-guarded API endpoints
//! - test redirect helpers for UI/API probing
//! - logging and persistence endpoints

/// OpenID Connect configuration injected as Rocket state.
///
/// Contains provider and client metadata required to build authorization URLs
/// and complete the authorization code exchange.

/// Query parameters accepted by the OIDC redirect callback endpoint.
///
/// Includes both success parameters (`code`, `state`) and provider error
/// parameters (`error`, `error_description`).

/// Name of the private cookie used to persist OAuth/OIDC `state` between
/// login initiation and redirect callback validation.

/// Generates a cryptographically secure, URL-safe OAuth state token.
///
/// Returns:
/// - `Ok(String)` with a base64url-no-padding encoded random value
/// - `Err(NetworkResponse)` if OS randomness is unavailable

/// Compares two strings in constant time (for equal-length inputs).
///
/// Intended to mitigate timing side-channel leakage during sensitive
/// comparisons such as OAuth state validation.

/// Removes the `Test` suffix from a function name when present.
///
/// Used to map test endpoints back to their corresponding API endpoint names.

/// Builds a redirect to a UI/API test target using the current function name
/// and optional encoded query test payload.
///
/// The function name is normalized by removing a trailing `Test` suffix.

/// Defines a token-protected test redirect GET endpoint.
///
/// Generated endpoint behavior:
/// - validates authorization token
/// - redirects to corresponding non-test route with encoded query payload

/// Catch-all OPTIONS handler for CORS preflight requests.

/// Returns the backend version string.

/// Returns the login URL as JSON.
///
/// This endpoint is excluded from OpenAPI generation.

/// Returns the logout URL as JSON for an authenticated user.

/// Logs out the current authenticated user and invalidates auth cookies/session.
///
/// Emits an audit log entry on successful logout.

/// Redirect endpoint for logout completion.
///
/// Redirect target is taken from application configuration.

/// Starts the OIDC login flow.
///
/// Behavior:
/// - generates and stores a short-lived private state cookie
/// - constructs provider authorization URL with required query params
/// - optionally appends preferred identity provider hint
/// - redirects client to provider login page

/// OIDC redirect/callback endpoint.
///
/// Validates provider response and state cookie, exchanges authorization code
/// for tokens, creates local authentication cookie, and redirects to the
/// configured post-login target.
///
/// Returns an error for:
/// - provider-reported authorization failures
/// - missing/invalid state or code
/// - token exchange/authentication failures

/// Returns whether the current request is authenticated.
///
/// Responds with `true` if a valid authenticated token exists and contains
/// a non-empty user id; otherwise returns `Unauthorized`.

/// Test endpoint: redirects to `getTableRowCount` with encoded query parameters.
///
/// Query format:
/// `table={tablename}[&filter=<base64 encoded filter JSON>]`

/// Returns row count for a table, optionally filtered by query.

/// Test endpoint: redirects to `getPatientList` with encoded query parameters.
///
/// Query format:
/// `table={tablename}[&filter=<base64 encoded filter JSON>]`

/// Returns a patient list, optionally filtered by query input.

/// Persists a UI log message for an authenticated user.
///
/// The stored message is prefixed with user identity metadata for auditing.

/// Persists patient data for an authenticated user.
///
/// Returns optional domain error payload details on validation/business failures.
use crate::ApiHelper::RequestGuards::AuthorizeToken::AuthorizeToken;
use crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken;
use crate::ApiHelper::RequestGuards::AuthError;
use crate::{
    ApiHelper::{
        EntityWrapper::{ WrapupPatient::WrapupPatient },
        RequestGuards::{ NetworkResponse::NetworkResponse, Redirector::Redirector },
    },
    RestApi::{ LogFromUx, handlers, query::QuerySearch },
};
use crate::RestApi::auth::authenticated_user_id;
use Entities::Data::{ Error::ErrorData, PatientCore::PatientCore };
use Infrastructure::MainSetup::MainConfigFactory;
use rocket::{ get, options, post, serde::json::Json };
use base64::Engine;
use rand::TryRngCore;
use rocket::http::{ Cookie, SameSite };
use rocket::form::FromForm;
use rocket_okapi::openapi;
use schemars::JsonSchema;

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

fn extract_function_name_from_test(function_name: &str) -> &str {
    const TEST_SUFFIX: &str = "Test";
    function_name.strip_suffix(TEST_SUFFIX).unwrap_or(function_name)
}

#[allow(non_snake_case)]
fn redirectToApiCall(
    function_name: &str,
    query: Option<QuerySearch>
) -> rocket::response::Redirect {
    let test_query = query.map(|value| value.testparams).unwrap_or_default();
    let main_config = MainConfigFactory::get_config();
    let base_url_extension = main_config.baseUrlExtension.unwrap_or_else(|| "/".to_string());
    let encoded = urlencoding::encode(&test_query);

    rocket::response::Redirect::to(
        format!(
            "{}/{}?query={}",
            base_url_extension,
            extract_function_name_from_test(function_name),
            encoded
        )
    )
}

macro_rules! test_redirect_route {
    ($fn_name:ident, $path:literal, $tag:literal) => {
        #[allow(non_snake_case)]
        #[function_name::named]
        #[openapi(tag = $tag)]
        #[get($path)]
        pub fn $fn_name(
            token: Result<AuthorizeToken<'_>, NetworkResponse>,
            query: Option<QuerySearch>,
        ) -> Result<rocket::response::Redirect, NetworkResponse> {
            let _ = token?;
            Ok(redirectToApiCall(function_name!(), query))
        }
    };
}

#[options("/<_..>")]
pub fn all_options() {}

#[function_name::named]
#[get("/version")]
pub fn getVersion() -> Result<String, NetworkResponse> {
    handlers::read_backend_version()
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

test_redirect_route!(
    getTableRowCountTest,
    "/getTableRowCountTest?<query..>",
    "Query: table={tablename}[&filter=<base64 encoded filter JSON>]"
);

#[function_name::named]
#[openapi(skip = true)]
#[get("/getTableRowCount?<query..>")]
pub fn getTableRowCount(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let user_id = authenticated_user_id(token.as_ref(), function_name!())?;
    handlers::get_table_row_count(&user_id, query)
}

test_redirect_route!(
    getPatientListTest,
    "/getPatientListTest?<query..>",
    "Query: table={tablename}[&filter=<base64 encoded filter JSON>]"
);

#[function_name::named]
#[openapi]
#[get("/getPatientList?<query>")]
pub fn getPatientList(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let user_id = authenticated_user_id(token.as_ref(), function_name!())?;
    handlers::get_patient_list(&user_id, query)
}

// test_redirect_route!(
//     getProcessListByIdTest,
//     "/getProcessListByIdTest?<query..>",
//     "Query: template=(true/false)[&pid={None/patientId}]"
// );

// test_redirect_route!(
//     getProcessByIdTest,
//     "/getProcessByIdTest?<query..>",
//     "Query: template=(true/false)&pid={processId/processValueId}"
// );

// test_redirect_route!(
//     getFormByIdTest,
//     "/getFormByIdTest?<query..>",
//     "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}"
// );

// test_redirect_route!(
//     getRecursiveFormByIdTest,
//     "/getRecursiveFormByIdTest?<query..>",
//     "Query: pid={processId/processValueId}&fid={formId}&pfvid={parentFormValueId}&cfvid={childFormValueId}"
// );

// test_redirect_route!(
//     getFieldExtensionTest,
//     "/getFieldExtensionTest?<query..>",
//     "Query: formid={formId}&fieldid={fieldId}&optionnames={optionNames}[&value={value}][&processValueId={processValueId}]"
// );

// test_redirect_route!(
//     getViewByProcessIdRowCountTest,
//     "/getViewByProcessIdRowCountTest?<query..>",
//     "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"
// );

// test_redirect_route!(
//     getViewByProcessIdTest,
//     "/getViewByProcessIdTest?<query..>",
//     "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"
// );

#[function_name::named]
#[openapi]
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
    handlers::persist_log_from_ui(message, Some(user_prefix))
}

#[function_name::named]
#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    patient: Json<WrapupPatient>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let user_id = authenticated_user_id(token.as_ref(), function_name!())?;
    handlers::persist_patient(&user_id, patient)
}
