#[cfg(feature = "login_required")]
use crate::ApiHelper::RequestGuards::AuthError;
#[cfg(feature = "login_required")]
use crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken;
/// API definition module for the EZF Backend REST API.
///
/// This module defines all REST API endpoints for the EZF (Electronic Health Record) system,
/// including authentication, patient management, process handling, and form operations.
///
/// # Features
///
/// The module supports two authentication modes via feature flags:
/// - `login_required`: Endpoints require Keycloak OIDC authentication
/// - `no_login_required`: Endpoints are publicly accessible with a system user
///
/// # OIDC Configuration
///
/// The [`OidcConfig`] struct holds Keycloak configuration parameters including base URL,
/// realm, client credentials, and redirect URI for OpenID Connect flow.
///
/// # Authentication Flow
///
/// 1. User initiates login via `/login` endpoint
/// 2. Redirected to Keycloak authorization endpoint
/// 3. User grants consent and is redirected to `/redirect` with authorization code
/// 4. Backend exchanges code for tokens via Keycloak token endpoint
/// 5. Session cookie is created and user is redirected to the application
///
/// # Endpoint Categories
///
/// ## Authentication Endpoints
/// - `GET /login` - Initiates OIDC login flow
/// - `GET /redirect` - Handles Keycloak redirect with authorization code
/// - `GET /logout` - Logs out user and clears session
/// - `GET /getLoginUrl` - Retrieves login URL
/// - `GET /getLogoutUrl` - Retrieves logout URL
/// - `GET /version` - Returns backend version
///
/// ## Data Query Endpoints
/// - `GET /getTableRowCount` - Gets row count for a table
/// - `GET /getPatientList` - Retrieves list of patients
/// - `GET /getProcessListById` - Gets processes by ID
/// - `GET /getProcessById` - Gets specific process details
/// - `GET /getFormById` - Retrieves form by ID
/// - `GET /getRecursiveFormById` - Gets nested forms
/// - `GET /getFieldExtension` - Gets field extension data
/// - `GET /getViewByProcessId` - Gets process views
///
/// ## Data Persistence Endpoints
/// - `POST /persistLogFromUi` - Logs UI events
/// - `POST /persistProcessTemplate` - Saves process templates
/// - `POST /persistProcessForm` - Saves process forms
/// - `POST /persistRecursiveProcessForm` - Saves nested process forms
/// - `POST /persistPatient` - Saves patient data
///
/// ## Test Endpoints
/// Test variants (suffixed with "Test") redirect to their corresponding production endpoints
/// with test parameters passed via query string.
///
/// # Authorization
///
/// - Protected endpoints validate OIDC tokens via [`AuthorizeToken`] guard
/// - Permission checks are performed on sensitive endpoints like form operations
/// - Authorized actions are logged with user information
///
/// # Error Handling
///
/// All endpoints return [`NetworkResponse`] errors for authentication failures,
/// validation errors, or data access issues.
#[cfg(feature = "login_required")]
use crate::ApiHelper::RequestGuards::AuthorizeToken::AuthorizeToken;
use crate::RestApi::SnvLoad::SnvLoadRequest;
#[cfg(feature = "login_required")]
use crate::RestApi::auth::is_authorized;
use crate::{
    ApiHelper::{
        EntityWrapper::{
            WrapupPatient::WrapupPatient, WrapupProcess::WrapupProcess,
            WrapupRecursiveProcess::WrapupRecursiveProcess,
        },
        RequestGuards::{NetworkResponse::NetworkResponse, Redirector::Redirector},
    },
    RestApi::{LogFromUx, handlers, query::QuerySearch},
};
use Entities::Data::SnvLoad::{SnvCacheResponse, SnvLoadResponse};
use Entities::Data::{
    Error::ErrorData, FieldExtensions::FieldExtensions, FormCore::Form, PatientCore::PatientCore,
    ProcessCore::Process, ViewByProcessCore::ViewByPatient,
};
use Infrastructure::MainSetup::MainConfigFactory;
#[cfg(feature = "login_required")]
use base64::Engine;
#[cfg(feature = "login_required")]
use rand::TryRngCore;
use rocket::form::FromForm;
#[cfg(feature = "login_required")]
use rocket::http::{Cookie, SameSite};
use rocket::{get, options, post, serde::json::Json};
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

#[cfg(feature = "login_required")]
const OIDC_STATE_COOKIE: &str = "OIDC_STATE";

#[cfg(feature = "login_required")]
fn create_oidc_state() -> Result<String, NetworkResponse> {
    let mut bytes = [0u8; 32];
    let mut random = rand::rngs::OsRng;
    random.try_fill_bytes(&mut bytes).map_err(|error| {
        NetworkResponse::InternalServerError(format!("Unable to create OAuth state: {error}"))
    })?;

    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

#[cfg(feature = "login_required")]
fn constant_time_equal(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }

    left.as_bytes()
        .iter()
        .zip(right.as_bytes())
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

fn extract_function_name_from_test(function_name: &str) -> &str {
    const TEST_SUFFIX: &str = "Test";
    function_name
        .strip_suffix(TEST_SUFFIX)
        .unwrap_or(function_name)
}

#[allow(non_snake_case)]
fn redirectToApiCall(
    function_name: &str,
    query: Option<QuerySearch>,
) -> rocket::response::Redirect {
    let test_query = query.map(|value| value.testparams).unwrap_or_default();
    let main_config = MainConfigFactory::get_config();
    let base_url_extension = main_config
        .baseUrlExtension
        .unwrap_or_else(|| "/".to_string());
    let encoded = urlencoding::encode(&test_query);

    rocket::response::Redirect::to(format!(
        "{}/{}?query={}",
        base_url_extension,
        extract_function_name_from_test(function_name),
        encoded
    ))
}

macro_rules! test_redirect_route_login {
    ($fn_name:ident, $path:literal, $tag:literal) => {
        #[cfg(feature = "login_required")]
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

macro_rules! test_redirect_route_no_login {
    ($fn_name:ident, $path:literal, $tag:literal) => {
        #[cfg(feature = "no_login_required")]
        #[allow(non_snake_case)]
        #[function_name::named]
        #[openapi(tag = $tag)]
        #[get($path)]
        pub fn $fn_name(query: Option<QuerySearch>) -> rocket::response::Redirect {
            redirectToApiCall(function_name!(), query)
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

#[cfg(feature = "login_required")]
#[allow(non_snake_case)]
/// Loads SNVs for one or more patients into the authenticated session cache.
///
/// A missing analysis is a successful domain response with
/// `status: "not_loaded"`; validation and technical failures use HTTP errors.
#[openapi(tag = "Genetic data")]
#[post("/loadSnvData", format = "json", data = "<request>")]
pub fn loadSnvData(
    token: Result<&AuthenticateToken, AuthError>,
    request: Json<SnvLoadRequest>,
) -> Result<Json<SnvLoadResponse>, NetworkResponse> {
    let user = token.map_err(|error| NetworkResponse::Unauthorized(format!("{error:?}")))?;
    crate::RestApi::LogAuthorizedUser("loadSnvData", user);
    let patient_ids = request.validate().map_err(NetworkResponse::BadRequest)?;
    crate::ApiHelper::SnvLoad::load_snvs(&user.session_key, &user.user_id, &patient_ids)
        .map(Json)
        .map_err(NetworkResponse::InternalServerError)
}

#[cfg(feature = "login_required")]
#[allow(non_snake_case)]
/// Returns the current validated raw SNV dataset and derived map for the session.
///
/// This endpoint is temporary and intended only for Swagger-based integration
/// testing. It does not query the database or filter the cached data.
#[openapi(tag = "Genetic data")]
#[get("/getSnvCache")]
pub fn getSnvCache(
    token: Result<&AuthenticateToken, AuthError>,
) -> Result<Json<SnvCacheResponse>, NetworkResponse> {
    let user = token.map_err(|error| NetworkResponse::Unauthorized(format!("{error:?}")))?;
    crate::RestApi::LogAuthorizedUser("getSnvCache", user);
    match crate::ApiHelper::SnvLoad::current_session_cache(&user.session_key, &user.user_id) {
        Ok(Some(cache)) => Ok(Json(cache)),
        Ok(None) => Err(NetworkResponse::NotFound(
            "no SNV cache exists for the current session".to_owned(),
        )),
        Err(error) => Err(NetworkResponse::InternalServerError(error)),
    }
}

#[cfg(feature = "no_login_required")]
#[allow(non_snake_case)]
/// Loads SNVs for one or more patients into the development system-user cache.
///
/// A missing analysis is a successful domain response with
/// `status: "not_loaded"`; validation and technical failures use HTTP errors.
#[openapi(tag = "Genetic data")]
#[post("/loadSnvData", format = "json", data = "<request>")]
pub fn loadSnvData(
    request: Json<SnvLoadRequest>,
) -> Result<Json<SnvLoadResponse>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    let session_key = crate::ApiHelper::SnvLoad::session_cache_key(&format!("no-login:{user_id}"));
    let patient_ids = request.validate().map_err(NetworkResponse::BadRequest)?;
    crate::ApiHelper::SnvLoad::load_snvs(&session_key, &user_id, &patient_ids)
        .map(Json)
        .map_err(NetworkResponse::InternalServerError)
}

#[cfg(feature = "no_login_required")]
#[allow(non_snake_case)]
/// Returns the current development system-user SNV cache.
#[openapi(tag = "Genetic data")]
#[get("/getSnvCache")]
pub fn getSnvCache() -> Result<Json<SnvCacheResponse>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    let session_key = crate::ApiHelper::SnvLoad::session_cache_key(&format!("no-login:{user_id}"));
    match crate::ApiHelper::SnvLoad::current_session_cache(&session_key, &user_id) {
        Ok(Some(cache)) => Ok(Json(cache)),
        Ok(None) => Err(NetworkResponse::NotFound(
            "no SNV cache exists for the development system user".to_owned(),
        )),
        Err(error) => Err(NetworkResponse::InternalServerError(error)),
    }
}

#[cfg(feature = "login_required")]
#[openapi(skip = true)]
#[get("/getLoginUrl")]
pub fn getLoginUrl() -> Json<String> {
    Json(crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::loginurl().to_string())
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)]
#[get("/getLoginUrl")]
pub fn getLoginUrl() -> Redirector {
    let main_config = MainConfigFactory::get_config();
    Redirector::to(main_config.redirectafterlogin)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[get("/getLogoutUrl")]
pub fn getLogoutUrl(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
) -> Result<Json<String>, NetworkResponse> {
    let _ = crate::RestApi::auth::authenticated_user_id(token.as_ref(), function_name!())?;
    Ok(Json(
        crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::logouturl().to_string(),
    ))
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[get("/getlogout")]
pub fn getLogout(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    cookies: &rocket::http::CookieJar<'_>,
) -> Result<(), NetworkResponse> {
    let (authorized, _) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        let authorized = token?;
        if crate::ApiHelper::RequestGuards::AuthenticateManager::AuthenticateTokenFactory::Logout(
            cookies,
        ) {
            Common::Logging::Logger::Log::Dump(
                "Authorized user {} logged out successfully.",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Info,
                &[&format!(
                    "\x1b[31m{} ({} {})\x1b[0m",
                    authorized.user.username,
                    authorized.user.given_name,
                    authorized.user.family_name
                )],
            );
        }
    }

    Ok(())
}

#[cfg(feature = "login_required")]
#[get("/logout")]
pub fn logout() -> Redirector {
    Redirector::to(MainConfigFactory::get_config().redirectafterlogin)
}

#[cfg(feature = "login_required")]
#[get("/login")]
pub(crate) async fn login(
    cfg: &rocket::State<OidcConfig>,
    cookies: &rocket::http::CookieJar<'_>,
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
        .append_pair("response_mode", "query");

    Ok(rocket::response::Redirect::to(auth_url.to_string()))
}

#[cfg(feature = "login_required")]
#[get("/redirect?<query..>")]
pub async fn redirect(
    query: RedirectQuery,
    cfg: &rocket::State<OidcConfig>,
    cookies: &rocket::http::CookieJar<'_>,
) -> Result<Redirector, NetworkResponse> {
    if let Some(error) = query.error {
        return Err(NetworkResponse::BadRequest(format!(
            "Keycloak error: {}, description: {:?}",
            error, query.error_description
        )));
    }

    let returned_state = query
        .state
        .ok_or_else(|| NetworkResponse::BadRequest("Missing OAuth state".to_string()))?;

    let expected_state = cookies
        .get_private(OIDC_STATE_COOKIE)
        .map(|cookie| cookie.value().to_string())
        .ok_or_else(|| {
            NetworkResponse::Unauthorized("Missing or expired OAuth state cookie".to_string())
        })?;

    cookies.remove_private(
        Cookie::build(Cookie::new(OIDC_STATE_COOKIE, ""))
            .path("/")
            .build(),
    );

    if !constant_time_equal(&returned_state, &expected_state) {
        return Err(NetworkResponse::Unauthorized(
            "OAuth state validation failed".to_string(),
        ));
    }

    let code = query.code.ok_or_else(|| {
        NetworkResponse::BadRequest(
            "Missing authorization code. Expected /redirect?code=...".to_string(),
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
        crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::kctokenurl().as_str(),
    )
    .await?;

    if tokens.access_token.trim().is_empty() {
        return Err(NetworkResponse::Unauthorized(
            "OIDC provider returned an empty access token".to_string(),
        ));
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

#[cfg(feature = "login_required")]
#[get("/isAuthenticated")]
pub async fn isAuthenticated(
    token: Result<&AuthenticateToken, AuthError>,
) -> Result<Json<bool>, NetworkResponse> {
    let authenticated = token.map_err(|e| NetworkResponse::Unauthorized(format!("{:?}", e)))?;
    let result = if !authenticated.user_id.is_empty() {
        Ok(Json(true))
    } else {
        Err(NetworkResponse::Unauthorized(
            "User is not authenticated".to_string(),
        ))
    };

    result
}

test_redirect_route_login!(
    getTableRowCountTest,
    "/getTableRowCountTest?<query..>",
    "Query: table={tablename}[&filter=<base64 encoded filter JSON>]"
);
test_redirect_route_no_login!(
    getTableRowCountTest,
    "/getTableRowCountTest?<query..>",
    "Query: table={tablename}[&filter=<base64 encoded filter JSON>]"
);

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getTableRowCount?<query..>")]
pub fn getTableRowCount(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::get_table_row_count(&user_id, query)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[allow(non_snake_case)]
#[openapi(skip = true)]
#[get("/getTableRowCount?<query..>")]
pub fn getTableRowCount(query: Option<String>) -> Result<Json<Option<u32>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::get_table_row_count(&user_id, query)
}

test_redirect_route_login!(
    getPatientListTest,
    "/getPatientListTest?<query..>",
    "Query: table={tablename}[&filter=<base64 encoded filter JSON>]"
);
test_redirect_route_no_login!(
    getPatientListTest,
    "/getPatientListTest?<query..>",
    "Query: table={tablename}[&filter=<base64 encoded filter JSON>]"
);

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getPatientList?<query>")]
pub fn getPatientList(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::get_patient_list(&user_id, query)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)]
#[get("/getPatientList?<query>")]
pub fn getPatientList(
    query: Option<String>,
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::get_patient_list(&user_id, query)
}

test_redirect_route_login!(
    getProcessListByIdTest,
    "/getProcessListByIdTest?<query..>",
    "Query: template=(true/false)[&pid={None/patientId}]"
);
test_redirect_route_no_login!(
    getProcessListByIdTest,
    "/getProcessListByIdTest?<query..>",
    "Query: template=(true/false)[&pid={None/patientId}]"
);

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getProcessListById?<query..>")]
pub fn getProcessListById(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::get_process_list_by_id(&user_id, query)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)]
#[get("/getProcessListById?<query..>")]
pub fn getProcessListById(
    query: Option<String>,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::get_process_list_by_id(&user_id, query)
}

test_redirect_route_login!(
    getProcessByIdTest,
    "/getProcessByIdTest?<query..>",
    "Query: template=(true/false)&pid={processId/processValueId}"
);
test_redirect_route_no_login!(
    getProcessByIdTest,
    "/getProcessByIdTest?<query..>",
    "Query: template=(true/false)&pid={processId/processValueId}"
);

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getProcessById?<query..>")]
pub fn getProcessById(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::get_process_by_id(&user_id, query)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)]
#[get("/getProcessById?<query..>")]
pub fn getProcessById(query: Option<String>) -> Result<Json<Option<Process>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::get_process_by_id(&user_id, query)
}

test_redirect_route_login!(
    getFormByIdTest,
    "/getFormByIdTest?<query..>",
    "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}"
);
test_redirect_route_no_login!(
    getFormByIdTest,
    "/getFormByIdTest?<query..>",
    "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}"
);

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getFormById?<query..>")]
pub fn getFormById(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::get_form_by_id(&user_id, query)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)]
#[get("/getFormById?<query..>")]
pub fn getFormById(query: Option<String>) -> Result<Json<Option<Form>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::get_form_by_id(&user_id, query)
}

test_redirect_route_login!(
    getRecursiveFormByIdTest,
    "/getRecursiveFormByIdTest?<query..>",
    "Query: pid={processId/processValueId}&fid={formId}&pfvid={parentFormValueId}&cfvid={childFormValueId}"
);
test_redirect_route_no_login!(
    getRecursiveFormByIdTest,
    "/getRecursiveFormByIdTest?<query..>",
    "Query: pid={processId/processValueId}&fid={formId}&pfvid={parentFormValueId}&cfvid={childFormValueId}"
);

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getRecursiveFormById?<query..>")]
pub fn getRecursiveFormById(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<Form>>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::get_recursive_form_by_id(&user_id, query)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[allow(non_snake_case)]
#[openapi(skip = true)]
#[get("/getRecursiveFormById?<query..>")]
pub fn getRecursiveFormById(
    query: Option<String>,
) -> Result<Json<Option<Vec<Form>>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::get_recursive_form_by_id(&user_id, query)
}

test_redirect_route_login!(
    getFieldExtensionTest,
    "/getFieldExtensionTest?<query..>",
    "Query: formid={formId}&fieldid={fieldId}&optionnames={optionNames}[&value={value}][&processValueId={processValueId}]"
);
test_redirect_route_no_login!(
    getFieldExtensionTest,
    "/getFieldExtensionTest?<query..>",
    "Query: formid={formId}&fieldid={fieldId}&optionnames={optionNames}[&value={value}][&processValueId={processValueId}]"
);

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getFieldExtension?<query..>")]
pub fn getFieldExtension(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<FieldExtensions>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::get_field_extension(&user_id, query)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)]
#[get("/getFieldExtension?<query..>")]
pub fn getFieldExtension(
    query: Option<String>,
) -> Result<Json<Option<FieldExtensions>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::get_field_extension(&user_id, query)
}

test_redirect_route_login!(
    getViewByProcessIdRowCountTest,
    "/getViewByProcessIdRowCountTest?<query..>",
    "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"
);
test_redirect_route_no_login!(
    getViewByProcessIdRowCountTest,
    "/getViewByProcessIdRowCountTest?<query..>",
    "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"
);

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getViewByProcessIdRowCount?<query..>")]
pub fn getViewByProcessIdRowCount(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::get_view_by_process_id_row_count(&user_id, query)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)]
#[get("/getViewByProcessIdRowCount?<query..>")]
pub fn getViewByProcessIdRowCount(
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::get_view_by_process_id_row_count(&user_id, query)
}

test_redirect_route_login!(
    getViewByProcessIdTest,
    "/getViewByProcessIdTest?<query..>",
    "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"
);
test_redirect_route_no_login!(
    getViewByProcessIdTest,
    "/getViewByProcessIdTest?<query..>",
    "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"
);

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getViewByProcessId?<query..>")]
pub fn getViewByProcessId(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<ViewByPatient>>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::get_view_by_process_id(&user_id, query)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)]
#[get("/getViewByProcessId?<query..>")]
pub fn getViewByProcessId(
    query: Option<String>,
) -> Result<Json<Option<Vec<ViewByPatient>>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::get_view_by_process_id(&user_id, query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistLogFromUi", format = "json", data = "<message>")]
pub fn persistLogFromUi(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    message: Json<LogFromUx>,
) -> Result<(), NetworkResponse> {
    let (permitted, _) = is_authorized(token.as_ref(), function_name!())?;
    if permitted {
        let authorized = token?;
        let user_prefix = format!(
            "\x1b[31m{} ({} {})\x1b[0m",
            authorized.user.username, authorized.user.given_name, authorized.user.family_name
        );
        handlers::persist_log_from_ui(message, Some(user_prefix))
    } else {
        Ok(())
    }
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistLogFromUi", format = "json", data = "<message>")]
pub fn persistLogFromUi(message: Json<LogFromUx>) -> Result<(), NetworkResponse> {
    handlers::persist_log_from_ui(message, None)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistProcessTemplate", format = "json", data = "<template>")]
pub fn persistProcessTemplate(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    template: Json<serde_json::Value>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::persist_process_template(&user_id, template)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistProcessTemplate", format = "json", data = "<template>")]
pub fn persistProcessTemplate(
    template: Json<serde_json::Value>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::persist_process_template(&user_id, template)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistProcessForm", format = "json", data = "<process>")]
pub fn persistProcessForm(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    process: Json<WrapupProcess>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::persist_process_form(&user_id, process)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistProcessForm", format = "json", data = "<process>")]
pub fn persistProcessForm(
    process: Json<WrapupProcess>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::persist_process_form(&user_id, process)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistRecursiveProcessForm", format = "json", data = "<process>")]
pub fn persistRecursiveProcessForm(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    process: Json<WrapupRecursiveProcess>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::persist_recursive_process_form(&user_id, process)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistRecursiveProcessForm", format = "json", data = "<process>")]
pub fn persistRecursiveProcessForm(
    process: Json<WrapupRecursiveProcess>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::persist_recursive_process_form(&user_id, process)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    patient: Json<WrapupPatient>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let (authorized, user_id) = is_authorized(token.as_ref(), function_name!())?;
    if authorized {
        handlers::persist_patient(&user_id, patient)
    } else {
        Ok(Json(None))
    }
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    patient: Json<WrapupPatient>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let user_id = crate::RestApi::auth::system_user_id();
    handlers::persist_patient(&user_id, patient)
}
