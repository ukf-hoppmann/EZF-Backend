//! REST API route definitions for the User API, implemented with Rocket and `rocket_okapi`.
//!
//! # Overview
//! This module exposes read/query and persist endpoints for:
//! - patients
//! - processes (template and non-template)
//! - forms (including recursive forms)
//! - field extensions
//! - views by process
//! - authentication/login/logout helpers
//! - UX log persistence
//!
//! Most endpoints are implemented in two variants controlled by feature flags:
//! - `login_required`: requires authentication guards and uses the authenticated user identity.
//! - `no_login_required`: skips auth and uses `MainConfigFactory::getConfig().systemuser`.
//!
//! # Authentication and session flow
//! In `login_required` mode, the module supports an OIDC-style flow:
//! - `/login` builds and redirects to authorization URL.
//! - `/redirect` handles auth callback, exchanges code for tokens, creates session cookie, then redirects.
//! - `/getLoginUrl`, `/getLogoutUrl`, `/getlogout`, `/logout` provide login/logout utility routes.
//!
//! # Test redirect routes
//! Several `*Test` endpoints exist to redirect to the corresponding non-test route while passing
//! URL-encoded query content via `query=...`. The helper functions:
//! - strip the `Test` suffix from function names,
//! - preserve/encode test query input,
//! - redirect to configured `baseUrlExtension`.
//!
//! # Query handling and validation
//! Query values are parsed from raw URI query strings via helper functions.
//! Common validations include:
//! - mandatory parameter checks (`template`, `pid`, `fid`, etc.),
//! - boolean parsing (`template`, `includeinactives`),
//! - table restriction checks (currently only `patients` for table-validated operations).
//!
//! Invalid/missing inputs return `NetworkResponse::BadRequest`.
//!
//! # Read/query endpoints
//! Query endpoints typically return `Result<Json<Option<T>>, NetworkResponse>` where:
//! - `Some(data)` indicates successful retrieval,
//! - `None` indicates underlying processing returned an error/empty fallback path,
//! - `Err(NetworkResponse)` indicates request/authorization/validation failure.
//!
//! Main read capabilities include:
//! - row counts (`getTableRowCount`, `getViewByProcessIdRowCount`),
//! - patient listing,
//! - process listing/by-id (template and process-value modes),
//! - form by id,
//! - recursive form retrieval,
//! - field extension retrieval,
//! - views by process id.
//!
//! # Persist endpoints
//! Persist operations accept JSON payloads and return `Json<Option<ErrorData>>`:
//! - `persistProcessTemplate` imports template JSON,
//! - `persistProcessForm` stores process form data,
//! - `persistRecursiveProcessForm` stores recursive child form data,
//! - `persistPatient` stores patient data,
//! - `persistLogFromUi` stores/logs UX interaction messages.
//!
//! Persist wrappers (`WrapupProcess`, `WrapupRecursiveProcess`, `WrapupPatient`) are unpacked and
//! delegated to `processPersist*` functions. Processing errors are normalized into `ErrorData`.
//!
//! # Logging
//! The module logs:
//! - authorized user access per route (in auth mode),
//! - query parameter payloads for debugging,
//! - UX interaction details with level mapping and fallback behavior for unknown levels.
//!
//! # Notes
//! - `all_options` provides catch-all `OPTIONS` handling.
//! - `/version` executes backend service with `-V` and returns stdout as version string.
//! - OpenAPI exposure is selective (`openapi(skip = true)` on internal/helper-style routes).
use crate::{
    ApiHelper::{
        ApiCalls::{
            getProcessListByTemplate,
            processGetFieldExtension,
            processGetFormByFormId,
            processGetPatientCount,
            processGetPatientList,
            processGetProcessById,
            processGetProcessListByPatientId,
            processGetRecursiveFormByFormId,
            processGetTemplateForm,
            processGetTemplateProcess,
            processGetViewByProcessId,
            processGetViewByProcessIdRowCount,
            processImporter,
            processPersistPatient,
            processPersistProcessForm,
            processPersistRecursiveProcessForm,
        },
        EntityWrapper::{
            WrapupPatient::WrapupPatient,
            WrapupProcess::WrapupProcess,
            WrapupRecursiveProcess::WrapupRecursiveProcess,
        },
        RequestGuards::{ NetworkResponse::NetworkResponse, Redirector::Redirector },
    },
    RestApi::LogFromUx,
};
use rocket::{ get, options, post, serde::json::Json };
use rocket_okapi::openapi;
use schemars::JsonSchema;
use std::process::Command;
use Common::{
    Database::{ UriExtensionQueryKey, UriQueryKey },
    Helper::Functions::{ create_recursive_pattern, getHomeDir, to_static_str },
    Logging::Logger::Log,
    Net::{ getUrlQueryValueByKey, getUrlQueryValueByKeySeperatly },
};
use Entities::Data::{
    Error::ErrorData,
    FieldExtensions::FieldExtensions,
    FormCore::Form,
    PatientCore::PatientCore,
    PersistCore::PersistData,
    ProcessCore::Process,
    ViewByProcessCore::ViewByPatient,
};
use Infrastructure::{
    Datasource::{
        NO_RECURSIVE_VALUE,
        NO_STEP_NEXT_RECURSIVE_VALUE,
        RECURSIVE_VALUE,
        VerifiedTables,
    },
    MainSetup::MainConfigFactory,
};
use rocket::form::{ FromForm };

const DEFAULT_INCLUDE_INACTIVES: bool = false;

#[derive(Default, rocket::form::FromForm, JsonSchema)]
pub struct QuerySearch {
    pub(crate) testparams: String,
}

#[derive(Clone, rocket::form::FromForm, JsonSchema)]
pub struct OidcConfig {
    pub keycloak_base: String, // z. B. "https://keycloak.example.com"
    pub realm: String, // z. B. "myrealm"
    pub client_id: String, // z. B. "my-rust-backend"
    pub client_secret: String, // aus Keycloak Client Credentials
    pub redirect_uri: String, // exakt wie in Keycloak konfiguriert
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

fn table_validation(query: &'static str) -> Result<(), NetworkResponse> {
    let tablename = Common::Net::getUrlQueryValueByKey(
        query,
        &Common::Database::UriQueryKey::Table.to_string()
    );

    let result;
    if let Some(name) = tablename.as_ref() {
        let tableResult = name.to_uppercase().parse::<VerifiedTables>();
        let table = match tableResult {
            Ok(VerifiedTables::PATIENTS) => Ok(()),
            _ =>
                Err(
                    NetworkResponse::BadRequest(
                        "'patients' table only is supported for this operation".to_string()
                    )
                ),
        };
        result = table;
    } else {
        result = Err(
            NetworkResponse::BadRequest("Table name is missing for this operation".to_string())
        );
    }

    result
}

fn extractFunctionNameFromTest(functionName: &str) -> &str {
    const TEST: &'static str = "Test";
    if functionName.ends_with(TEST) {
        let endIndex = functionName.len() - TEST.len();
        &functionName[0..endIndex]
    } else {
        functionName
    }
}

fn redirectToApiCall(functionName: &str, query: Option<QuerySearch>) -> rocket::response::Redirect {
    let testQuery = match query {
        Some(x) => Some(x.testparams),
        None => None,
    };

    let mainConfig = MainConfigFactory::getConfig();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let encoded = urlencoding::encode(to_static_str(testQuery.unwrap_or_default()));
    rocket::response::Redirect::to(
        format!(
            "{}/{}?query={}",
            baseUrlExtension,
            extractFunctionNameFromTest(functionName),
            encoded.to_string()
        )
    )
}

////////////////////////////////////////////////////////////////////////////////////////

#[options("/<_..>")]
pub fn all_options() {}

#[cfg(feature = "login_required")]
#[function_name::named]
#[get("/version")]
pub fn getVersion(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >
) -> Result<String, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0.2), function_name!()]
    );

    let mainConfig = MainConfigFactory::getConfig();
    let backendService = format!("{}{}BackendSrv", getHomeDir(), mainConfig.servicelocation);
    let output = Command::new(backendService)
        .arg("-V")
        .output()
        .unwrap_or_else(|e| panic!("failed to execute backend service: {}", e));

    let version = String::from_utf8(output.stdout).unwrap();
    Ok(version)
}

#[cfg(feature = "no_login_required")]
#[get("/version")]
pub fn getVersion() -> String {
    let mainConfig = MainConfigFactory::getConfig();
    let backendService = format!("{}{}BackendSrv", getHomeDir(), mainConfig.servicelocation);
    let output = Command::new(backendService)
        .arg("-V")
        .output()
        .unwrap_or_else(|e| panic!("failed to execute backend service: {}", e));

    let version = String::from_utf8(output.stdout).unwrap();
    version
}

#[cfg(feature = "login_required")]
#[openapi(skip = true)]
#[get("/getLoginUrl")]
pub fn getLoginUrl(_key: crate::ApiHelper::RequestGuards::ApiKey::ApiKey<'_>) -> Json<String> {
    Json(crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::loginurl().to_string())
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)]
#[get("/getLoginUrl")]
pub fn getLoginUrl() -> Redirector {
    let mainConfig = MainConfigFactory::getConfig();
    let firstname = "UX";
    let lastname = "HAS NO LOGIN";

    let url = format!(
        "{}?firstName={}&lastName={}",
        mainConfig.redirectafterlogin,
        &firstname,
        &lastname
    );

    Redirector::to(url)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[get("/getLogoutUrl")]
pub fn getLogoutUrl(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >
) -> Result<Json<String>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    Ok(Json(crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::logouturl().to_string()))
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[get("/getlogout")]
pub fn getLogout(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    cookies: &rocket::http::CookieJar<'_>
) -> Result<(), NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);
    if
        crate::ApiHelper::RequestGuards::AuthenticateManager::AuthenticateTokenFactory::Logout(
            cookies
        )
    {
        Common::Logging::Logger::Log::Dump(
            "Authorized user {} logged out successfully.",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[&format!("\x1b[31m{} ({} {})\x1b[0m", token.0.2, token.0.3, token.0.4)]
        );
    }

    Ok(())
}

#[cfg(feature = "login_required")]
#[get("/logout")]
pub fn logout() -> Redirector {
    let mainConfig = MainConfigFactory::getConfig();
    Redirector::to(mainConfig.redirectafterlogin)
}

#[cfg(feature = "login_required")]
#[get("/login")]
pub(crate) async fn login(cfg: &rocket::State<OidcConfig>) -> rocket::response::Redirect {
    let mut auth_url = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::authurl();

    auth_url
        .query_pairs_mut()
        .append_pair("client_id", &cfg.client_id)
        .append_pair("redirect_uri", &cfg.redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", "openid email profile")
        .append_pair("state", "authentication")
        .append_pair("response_mode", "query");

    rocket::response::Redirect::to(auth_url.to_string())
}

#[cfg(feature = "login_required")]
#[get("/authorizedclient/<firstname>/<lastname>")]
pub fn authorizedclient(firstname: &str, lastname: &str) -> Result<Redirector, NetworkResponse> {
    let mainConfig = MainConfigFactory::getConfig();
    let url = format!(
        "{}?firstName={}&lastName={}",
        mainConfig.redirectafterlogin,
        firstname,
        lastname
    );

    Ok(Redirector::to(url))
}

#[cfg(feature = "login_required")]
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

    let code = query.code.ok_or_else(|| {
        NetworkResponse::BadRequest(
            "Missing authorization code. Expected /redirect?code=...".to_string()
        )
    })?;

    let state = query.state.ok_or_else(|| {
        NetworkResponse::BadRequest("Missing state".to_string())
    })?;

    let mainConfig = MainConfigFactory::getConfig();

    let mut path = std::path::PathBuf::from(getHomeDir());
    path.push(mainConfig.deploymentlocation);

    let tokens = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::exchange_code_for_tokens(
        &path,
        &code,
        cfg,
        crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::kctokenurl().as_str()
    ).await?;

    let mut redirectUri = mainConfig.redirectafterlogin;

    let redirect = if state == "authentication" {
        if !tokens.access_token.is_empty() {
            let mut firstname = "<first name>".to_string();
            let mut lastname = "<last name>".to_string();
            let cookie_option =
                crate::ApiHelper::RequestGuards::AuthenticateManager::AuthenticateTokenFactory::Authenticate(
                    &path,
                    &tokens.access_token,
                    &mut firstname,
                    &mut lastname
                );

            let cookie_value = if let Some(cookie) = cookie_option {
                Some(cookie)
            } else {
                Common::Logging::Logger::Log::Dump(
                    "Failed to create session cookie for user",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Warn,
                    &[]
                );
                None
            };

            if cookie_value.is_some() {
                cookies.add_private(cookie_value.unwrap());

                let encoded_url = format!(
                    "{}/{}",
                    urlencoding::encode(&firstname).to_string(),
                    urlencoding::encode(&lastname).to_string()
                );

                redirectUri = format!("{}/{}", mainConfig.loginauthorizedclient, encoded_url);
            }
        }

        Redirector::to(redirectUri)
    } else {
        Redirector::to(redirectUri)
    };

    Ok(redirect)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}[&filter=<base64 encoded filter JSON>]")]
#[get("/getTableRowCountTest?<query..>")]
pub fn getTableRowCountTest(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<QuerySearch>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "no_login_required")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}[&filter=<base64 encoded filter JSON>]")]
#[get("/getTableRowCountTest?<query..>")]
pub fn getTableRowCountTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getTableRowCount?<query..>")]
pub fn getTableRowCount(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<String>
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        table_validation(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Table row count parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let userIdent = token.0.2.to_string();
    let result = processGetPatientCount(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getTableRowCount?<query..>")]
pub fn getTableRowCount(query: Option<String>) -> Result<Json<Option<u32>>, NetworkResponse> {
    if query.is_some() {
        table_validation(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Table row count parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;

    let result = processGetPatientCount(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}[&filter=<base64 encoded filter JSON>]")]
#[get("/getPatientListTest?<query..>")]
pub fn getPatientListTest(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<QuerySearch>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "no_login_required")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}[&filter=<base64 encoded filter JSON>]")]
#[get("/getPatientListTest?<query..>")]
pub fn getPatientListTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally]
#[get("/getPatientList?<query>")]
pub fn getPatientList(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<String>
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        table_validation(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Patient list parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let userIdent = token.0.2.to_string();
    let result = processGetPatientList(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally]
#[get("/getPatientList?<query>")]
pub fn getPatientList(
    query: Option<String>
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    if query.is_some() {
        table_validation(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Patient list parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;
    let result = processGetPatientList(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(tag = "Query: template=(true/false)[&pid={None/patientId}]")]
#[get("/getProcessListByIdTest?<query..>")]
pub fn getProcessListByIdTest(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<QuerySearch>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "no_login_required")]
#[function_name::named]
#[openapi(tag = "Query: template=(true/false)[&pid={None/patientId}]")]
#[get("/getProcessListByIdTest?<query..>")]
pub fn getProcessListByIdTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessListById?<query..>")]
pub fn getProcessListById(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<String>
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Process list parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref isTemplateStr = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::Template.to_string()
        ).ok_or_else(|| {
            NetworkResponse::BadRequest("Missing template flag parameter".to_string())
        })?;

        let isTemplate = isTemplateStr
            .parse::<bool>()
            .or_else(|_s| {
                Err(NetworkResponse::BadRequest("Wrong template flag value ".to_string()))
            })?;

        let result;
        let ref userIdent = token.0.2.to_string();

        if isTemplate {
            let ref isIncludeinactivesStr = getUrlQueryValueByKey(
                uri,
                &UriQueryKey::IncludeInactives.to_string()
            ).unwrap_or(DEFAULT_INCLUDE_INACTIVES.to_string());

            let isIncludeInactives = isIncludeinactivesStr
                .parse::<bool>()
                .or_else(|_s| {
                    Err(
                        NetworkResponse::BadRequest(
                            "Wrong include inactives flag value ".to_string()
                        )
                    )
                })?;

            result = getProcessListByTemplate(userIdent, isIncludeInactives);
        } else {
            let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(|| {
                NetworkResponse::BadRequest("Missing patient ID parameter".to_string())
            })?;

            result = processGetProcessListByPatientId(userIdent, id);
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessListById?<query..>")]
pub fn getProcessListById(
    query: Option<String>
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Process list parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref isTemplateStr = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::Template.to_string()
        ).ok_or_else(|| {
            NetworkResponse::BadRequest("Missing template flag parameter".to_string())
        })?;

        let isTemplate = isTemplateStr
            .parse::<bool>()
            .or_else(|_s| {
                Err(NetworkResponse::BadRequest("Wrong template flag value ".to_string()))
            })?;

        let result;
        let mainConfig = MainConfigFactory::getConfig();
        let ref userIdent = mainConfig.systemuser;

        if isTemplate {
            let ref isIncludeinactivesStr = getUrlQueryValueByKey(
                uri,
                &UriQueryKey::IncludeInactives.to_string()
            ).unwrap_or(DEFAULT_INCLUDE_INACTIVES.to_string());

            let isIncludeInactives = isIncludeinactivesStr
                .parse::<bool>()
                .or_else(|_s| {
                    Err(
                        NetworkResponse::BadRequest(
                            "Wrong include inactives flag value ".to_string()
                        )
                    )
                })?;

            result = getProcessListByTemplate(userIdent, isIncludeInactives);
        } else {
            let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(|| {
                NetworkResponse::BadRequest("Missing patient ID parameter".to_string())
            })?;

            result = processGetProcessListByPatientId(userIdent, id);
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}")]
#[get("/getProcessByIdTest?<query..>")]
pub fn getProcessByIdTest(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<QuerySearch>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "no_login_required")]
#[function_name::named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}")]
#[get("/getProcessByIdTest?<query..>")]
pub fn getProcessByIdTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessById?<query..>")]
pub fn getProcessById(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<String>
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Process parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref isTemplateStr = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::Template.to_string()
        ).ok_or_else(|| {
            NetworkResponse::BadRequest("Missing template flag parameter".to_string())
        })?;

        let isTemplate = isTemplateStr
            .parse::<bool>()
            .or_else(|_s| {
                Err(NetworkResponse::BadRequest("Wrong template flag value ".to_string()))
            })?;

        let ref userIdent = token.0.2.to_string();
        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing ID parameter".to_string())
        )?;

        let result;
        if isTemplate {
            let ref isIncludeinactivesStr = getUrlQueryValueByKey(
                uri,
                &UriQueryKey::IncludeInactives.to_string()
            ).unwrap_or(DEFAULT_INCLUDE_INACTIVES.to_string());

            let isIncludeInactives = isIncludeinactivesStr
                .parse::<bool>()
                .or_else(|_s| {
                    Err(
                        NetworkResponse::BadRequest(
                            "Wrong include inactives flag value ".to_string()
                        )
                    )
                })?;

            result = processGetTemplateProcess(userIdent, id, isIncludeInactives);
            // processId is meant
        } else {
            result = processGetProcessById(userIdent, id, false); // processValueId is meant
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessById?<query..>")]
pub fn getProcessById(query: Option<String>) -> Result<Json<Option<Process>>, NetworkResponse> {
    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Process parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref isTemplateStr = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::Template.to_string()
        ).ok_or_else(|| {
            NetworkResponse::BadRequest("Missing template flag parameter".to_string())
        })?;

        let isTemplate = isTemplateStr
            .parse::<bool>()
            .or_else(|_s| {
                Err(NetworkResponse::BadRequest("Wrong template flag value ".to_string()))
            })?;

        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing ID parameter".to_string())
        )?;

        let result;
        let mainConfig = MainConfigFactory::getConfig();
        let ref userIdent = mainConfig.systemuser;

        if isTemplate {
            let ref isIncludeinactivesStr = getUrlQueryValueByKey(
                uri,
                &UriQueryKey::IncludeInactives.to_string()
            ).unwrap_or(DEFAULT_INCLUDE_INACTIVES.to_string());

            let isIncludeInactives = isIncludeinactivesStr
                .parse::<bool>()
                .or_else(|_s| {
                    Err(
                        NetworkResponse::BadRequest(
                            "Wrong include inactives flag value ".to_string()
                        )
                    )
                })?;
            result = processGetTemplateProcess(userIdent, id, isIncludeInactives);
            // processId is meant
        } else {
            result = processGetProcessById(userIdent, id, false); // processValueId is meant
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}")]
#[get("/getFormByIdTest?<query..>")]
pub fn getFormByIdTest(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<QuerySearch>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "no_login_required")]
#[function_name::named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}")]
#[get("/getFormByIdTest?<query..>")]
pub fn getFormByIdTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getFormById?<query..>")]
pub fn getFormById(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<String>
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref isTemplateStr = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::Template.to_string()
        ).ok_or_else(|| {
            NetworkResponse::BadRequest("Missing template flag parameter".to_string())
        })?;

        let isTemplate = isTemplateStr
            .parse::<bool>()
            .or_else(|_s| {
                Err(NetworkResponse::BadRequest("Wrong template flag value ".to_string()))
            })?;

        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing ID parameter".to_string())
        )?;

        let ref formId = getUrlQueryValueByKey(uri, &UriQueryKey::FId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing form ID parameter".to_string())
        )?;

        let result;
        let ref userIdent = token.0.2.to_string();

        if isTemplate {
            let ref isIncludeinactivesStr = getUrlQueryValueByKey(
                uri,
                &UriQueryKey::IncludeInactives.to_string()
            ).unwrap_or(DEFAULT_INCLUDE_INACTIVES.to_string());

            let isIncludeInactives = isIncludeinactivesStr
                .parse::<bool>()
                .or_else(|_s| {
                    Err(
                        NetworkResponse::BadRequest(
                            "Wrong include inactives flag value ".to_string()
                        )
                    )
                })?;

            let ref recursive_pattern = create_recursive_pattern((
                NO_RECURSIVE_VALUE,
                NO_STEP_NEXT_RECURSIVE_VALUE,
            ));

            result = processGetTemplateForm(
                userIdent,
                id,
                formId,
                isIncludeInactives,
                recursive_pattern
            );
            // processId is meant
        } else {
            let ref recursive_pattern = create_recursive_pattern((
                NO_RECURSIVE_VALUE,
                NO_STEP_NEXT_RECURSIVE_VALUE,
            ));

            result = processGetFormByFormId(userIdent, id, formId, false, recursive_pattern);
            // processValueId is meant
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getFormById?<query..>")]
pub fn getFormById(query: Option<String>) -> Result<Json<Option<Form>>, NetworkResponse> {
    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref isTemplateStr = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::Template.to_string()
        ).ok_or_else(|| {
            NetworkResponse::BadRequest("Missing template flag parameter".to_string())
        })?;

        let isTemplate = isTemplateStr
            .parse::<bool>()
            .or_else(|_s| {
                Err(NetworkResponse::BadRequest("Wrong template flag value ".to_string()))
            })?;

        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing ID parameter".to_string())
        )?;

        let ref formId = getUrlQueryValueByKey(uri, &UriQueryKey::FId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing form ID parameter".to_string())
        )?;

        let result;
        let mainConfig = MainConfigFactory::getConfig();
        let ref userIdent = mainConfig.systemuser;

        if isTemplate {
            let ref isIncludeinactivesStr = getUrlQueryValueByKey(
                uri,
                &UriQueryKey::IncludeInactives.to_string()
            ).unwrap_or(DEFAULT_INCLUDE_INACTIVES.to_string());

            let isIncludeInactives = isIncludeinactivesStr
                .parse::<bool>()
                .or_else(|_s| {
                    Err(
                        NetworkResponse::BadRequest(
                            "Wrong include inactives flag value ".to_string()
                        )
                    )
                })?;

            let ref recursive_pattern = create_recursive_pattern((
                RECURSIVE_VALUE,
                NO_STEP_NEXT_RECURSIVE_VALUE,
            ));

            result = processGetTemplateForm(
                userIdent,
                id,
                formId,
                isIncludeInactives,
                recursive_pattern
            );
            // processId is meant
        } else {
            let ref recursive_pattern = create_recursive_pattern((
                NO_RECURSIVE_VALUE,
                NO_STEP_NEXT_RECURSIVE_VALUE,
            ));

            result = processGetFormByFormId(userIdent, id, formId, false, recursive_pattern);
            // processValueId is meant
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(
    tag = "Query: pid={processId/processValueId}&fid={formId}&pfvid={parentFormValueId}&cfvid={childFormValueId}"
)]
#[get("/getRecursiveFormByIdTest?<query..>")]
pub fn getRecursiveFormByIdTest(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<QuerySearch>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "no_login_required")]
#[function_name::named]
#[openapi(
    tag = "Query: pid={processId/processValueId}&fid={formId}&pfvid={parentFormValueId}&cfvid={childFormValueId}"
)]
#[get("/getRecursiveFormByIdTest?<query..>")]
pub fn getRecursiveFormByIdTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getRecursiveFormById?<query..>")]
pub fn getRecursiveFormById(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<String>
) -> Result<Json<Option<Vec<Form>>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing ID parameter".to_string())
        )?;

        let ref formId = getUrlQueryValueByKey(uri, &UriQueryKey::FId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing form ID parameter".to_string())
        )?;

        let ref parentFormValueId = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::PFvId.to_string()
        ).ok_or_else(|| {
            NetworkResponse::BadRequest("Missing parent value Id parameter".to_string())
        })?;

        let ref childFormValueId = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::CFvId.to_string()
        ).unwrap_or("*".to_string());

        let result;
        let ref userIdent = token.0.2.to_string();

        let ref recursive_pattern = create_recursive_pattern((
            RECURSIVE_VALUE,
            NO_STEP_NEXT_RECURSIVE_VALUE,
        ));

        result = processGetRecursiveFormByFormId(
            userIdent,
            id,
            formId,
            parentFormValueId,
            childFormValueId,
            false,
            recursive_pattern // recursive flag is true for non-template as well since processValueId is supported in both template and non-template forms
        );
        // processValueId is meant

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getRecursiveFormById?<query..>")]
pub fn getRecursiveFormById(
    query: Option<String>
) -> Result<Json<Option<Vec<Form>>>, NetworkResponse> {
    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing ID parameter".to_string())
        )?;

        let ref formId = getUrlQueryValueByKey(uri, &UriQueryKey::FId.to_string()).ok_or_else(||
            NetworkResponse::BadRequest("Missing form ID parameter".to_string())
        )?;

        let ref parentFormValueId = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::PFvId.to_string()
        ).ok_or_else(|| {
            NetworkResponse::BadRequest("Missing parent value Id parameter".to_string())
        })?;

        let ref childFormValueId = getUrlQueryValueByKey(
            uri,
            &UriQueryKey::CFvId.to_string()
        ).unwrap_or("*".to_string());

        let result;
        let mainConfig = MainConfigFactory::getConfig();
        let ref userIdent = mainConfig.systemuser;

        let ref recursive_pattern = create_recursive_pattern((
            RECURSIVE_VALUE,
            NO_STEP_NEXT_RECURSIVE_VALUE,
        ));

        result = processGetRecursiveFormByFormId(
            userIdent,
            id,
            formId,
            parentFormValueId,
            childFormValueId,
            false,
            recursive_pattern
        );

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(
    tag = "Query: formid={formId}&fieldid={fieldId}&optionnames={optionNames}[&value={value}][&processValueId={processValueId}]"
)]
#[get("/getFieldExtensionTest?<query..>")]
pub fn getFieldExtensionTest(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<QuerySearch>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "no_login_required")]
#[function_name::named]
#[openapi(
    tag = "Query: formid={formId}&fieldid={fieldId}&optionnames={optionNames}[&value={value}][&processValueId={processValueId}]"
)]
#[get("/getFieldExtensionTest?<query..>")]
pub fn getFieldExtensionTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getFieldExtension?<query..>")]
pub fn getFieldExtension(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<String>
) -> Result<Json<Option<FieldExtensions>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Field extension parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref form_id = getUrlQueryValueByKey(
            uri,
            &UriExtensionQueryKey::FormId.to_string()
        ).ok_or_else(|| NetworkResponse::BadRequest("Missing form id parameter".to_string()))?;

        let ref field_id = getUrlQueryValueByKey(
            uri,
            &UriExtensionQueryKey::FieldId.to_string()
        ).ok_or_else(|| NetworkResponse::BadRequest("Missing field id parameter".to_string()))?;

        let ref option_names = getUrlQueryValueByKey(
            uri,
            &UriExtensionQueryKey::OptionNames.to_string()
        ).ok_or_else(|| NetworkResponse::BadRequest("Missing option name parameter".to_string()))?;

        let value = getUrlQueryValueByKeySeperatly(
            &filter,
            &UriExtensionQueryKey::Value.to_string()
        );

        let process_value_id = getUrlQueryValueByKey(
            uri,
            &UriExtensionQueryKey::ProcessValueId.to_string()
        );

        let userIdent = token.0.2.to_string();
        let result = processGetFieldExtension(
            &userIdent,
            form_id,
            field_id,
            option_names,
            value.as_ref(),
            process_value_id.as_ref()
        );
        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getFieldExtension?<query..>")]
pub fn getFieldExtension(
    query: Option<String>
) -> Result<Json<Option<FieldExtensions>>, NetworkResponse> {
    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Field extension parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter.to_lowercase());

        let ref form_id = getUrlQueryValueByKey(
            uri,
            &UriExtensionQueryKey::FormId.to_string()
        ).ok_or_else(|| NetworkResponse::BadRequest("Missing form id parameter".to_string()))?;

        let ref field_id = getUrlQueryValueByKey(
            uri,
            &UriExtensionQueryKey::FieldId.to_string()
        ).ok_or_else(|| NetworkResponse::BadRequest("Missing field id parameter".to_string()))?;

        let ref option_names = getUrlQueryValueByKey(
            uri,
            &UriExtensionQueryKey::OptionNames.to_string()
        ).ok_or_else(|| NetworkResponse::BadRequest("Missing field id parameter".to_string()))?;

        let value = getUrlQueryValueByKeySeperatly(
            &filter,
            &UriExtensionQueryKey::Value.to_string()
        );

        let process_value_id = getUrlQueryValueByKey(
            uri,
            &UriExtensionQueryKey::ProcessValueId.to_string()
        );

        let mainConfig = MainConfigFactory::getConfig();
        let userIdent = mainConfig.systemuser;
        let result = processGetFieldExtension(
            &userIdent,
            form_id,
            field_id,
            option_names,
            value.as_ref(),
            process_value_id.as_ref()
        );
        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]")]
#[get("/getViewByProcessIdRowCountTest?<query..>")]
pub fn getViewByProcessIdRowCountTest(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<QuerySearch>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "no_login_required")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]")]
#[get("/getViewByProcessIdRowCountTest?<query..>")]
pub fn getViewByProcessIdRowCountTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessIdRowCount?<query..>")]
pub fn getViewByProcessIdRowCount(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<String>
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        table_validation(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Table row count parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let userIdent = token.0.2.to_string();
    let result = processGetViewByProcessIdRowCount(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessIdRowCount?<query..>")]
pub fn getViewByProcessIdRowCount(
    query: Option<String>
) -> Result<Json<Option<u32>>, NetworkResponse> {
    if query.is_some() {
        table_validation(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Table row count parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;
    let result = processGetViewByProcessIdRowCount(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]")]
#[get("/getViewByProcessIdTest?<query..>")]
pub fn getViewByProcessIdTest(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<QuerySearch>
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "no_login_required")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]")]
#[get("/getViewByProcessIdTest?<query..>")]
pub fn getViewByProcessIdTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessId?<query..>")]
pub fn getViewByProcessId(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    query: Option<String>
) -> Result<Json<Option<Vec<ViewByPatient>>>, NetworkResponse> {
    //) -> Result<Json<Option<ViewByProcess>>, NetworkResponse> { GKO
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        table_validation(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let userIdent = token.0.2.to_string();
    let result = processGetViewByProcessId(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        //Ok(data) => Json(Some(data.first().unwrap().clone())), GKO
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "no_login_required")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessId?<query..>")]
pub fn getViewByProcessId(
    query: Option<String>
) -> Result<Json<Option<Vec<ViewByPatient>>>, NetworkResponse> {
    //) -> Result<Json<Option<ViewByProcess>>, NetworkResponse> { GKO

    if query.is_some() {
        table_validation(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()]
        );
    }

    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;
    let result = processGetViewByProcessId(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        //Ok(data) => Json(Some(data.first().unwrap().clone())), GKO
        Err(_) => Json(None),
    };

    Ok(returnData)
}

//////////////////////
//// persist endpoints
///

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistLogFromUi", format = "json", data = "<message>")]
pub fn persistLogFromUi(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    message: Json<LogFromUx>
) -> Result<(), NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let logObjects = &message.0;

    let mut levelFilter = match Log::GetLevel(&logObjects.logLevel.to_lowercase()) {
        Some(levelFilter) => levelFilter,
        None => log::LevelFilter::Off,
    };

    if levelFilter == log::LevelFilter::Off {
        levelFilter = log::LevelFilter::Error;
        Common::Logging::Logger::Log::Dump(
            "{}",
            Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
            levelFilter,
            &[&format!("Wrong log level: {}", &logObjects.logLevel)]
        );
    } else {
        if logObjects.action.is_some() {
            let logMessage = format!(
                "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{} ({} {})\x1b[0m - Action: \x1b[33m{}\x1b[0m",
                token.0.2,
                token.0.3,
                token.0.4,
                logObjects.action.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage]
            );
        }

        if logObjects.element.is_some() {
            let logMessage = format!(
                "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{} ({} {})\x1b[0m - Element: \x1b[33m{}\x1b[0m",
                token.0.2,
                token.0.3,
                token.0.4,
                logObjects.element.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage]
            );
        }

        if logObjects.message.is_some() {
            let logMessage = format!(
                "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{} ({} {})\x1b[0m - Message: \x1b[33m{}\x1b[0m",
                token.0.2,
                token.0.3,
                token.0.4,
                logObjects.message.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage]
            );
        }

        if logObjects.logObject.is_some() {
            let logMessage = format!(
                "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{} ({} {})\x1b[0m - Object: \x1b[33m{}\x1b[0m",
                token.0.2,
                token.0.3,
                token.0.4,
                logObjects.logObject.as_ref().unwrap().to_string()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage]
            );
        }
    }

    Ok(())
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistLogFromUi", format = "json", data = "<message>")]
pub fn persistLogFromUi(message: Json<LogFromUx>) -> Result<(), NetworkResponse> {
    let logObjects = &message.0;

    let mut levelFilter = match Log::GetLevel(&logObjects.logLevel.to_lowercase()) {
        Some(levelFilter) => levelFilter,
        None => log::LevelFilter::Off,
    };

    if levelFilter == log::LevelFilter::Off {
        levelFilter = log::LevelFilter::Error;
        Common::Logging::Logger::Log::Dump(
            "{}",
            Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
            levelFilter,
            &[&format!("Wrong log level: {}", &logObjects.logLevel)]
        );
    } else {
        if logObjects.action.is_some() {
            let logMessage = format!(
                "Action: \x1b[33m{}\x1b[0m",
                logObjects.action.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage]
            );
        }

        if logObjects.element.is_some() {
            let logMessage = format!(
                "Element: \x1b[33m{}\x1b[0m",
                logObjects.element.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage]
            );
        }

        if logObjects.message.is_some() {
            let logMessage = format!(
                "Message: \x1b[33m{}\x1b[0m",
                logObjects.message.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage]
            );
        }

        if logObjects.logObject.is_some() {
            let logMessage = format!(
                "Object: \x1b[33m{}\x1b[0m",
                logObjects.logObject.as_ref().unwrap().to_string()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage]
            );
        }
    }

    Ok(())
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistProcessTemplate", format = "json", data = "<template>")]
pub fn persistProcessTemplate(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    template: Json<serde_json::Value>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0.2.to_string();
    let valueResult = serde_json::from_str(&template.to_string());
    let result = match valueResult {
        Ok(value) => processImporter(&userIdent, &value, true), // loads the template into database
        Err(e) =>
            Some(
                ErrorData::new(
                    &format!(
                        "{} on {}.",
                        "Failed to load file into database",
                        chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC").to_string()
                    ),
                    Some(&e.to_string())
                )
            ),
    };

    Ok(Json(result))
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistProcessTemplate", format = "json", data = "<template>")]
pub fn persistProcessTemplate(
    template: Json<serde_json::Value>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;
    let valueResult = serde_json::from_str(&template.to_string());
    let result = match valueResult {
        Ok(value) => processImporter(&userIdent, &value, true), // loads the template into database
        Err(e) =>
            Some(
                ErrorData::new(
                    &format!(
                        "{} on {}.",
                        "Failed to load file into database",
                        chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC").to_string()
                    ),
                    Some(&e.to_string())
                )
            ),
    };

    Ok(Json(result))
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistProcessForm", format = "json", data = "<process>")]
pub fn persistProcessForm(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    process: Json<WrapupProcess>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0.2.to_string();
    let data: WrapupProcess = process.into_inner();
    let result = processPersistProcessForm(
        &userIdent,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        &data.processForm
    );

    let value;
    if result.is_err() {
        value = PersistData {
            data: None,
            error: Some(result.err().unwrap()),
        };
    } else {
        value = result.ok().unwrap();
    }

    let error = value.error;
    Ok(Json(error))
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistProcessForm", format = "json", data = "<process>")]
pub fn persistProcessForm(
    process: Json<WrapupProcess>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;
    let data: WrapupProcess = process.into_inner();
    let result = processPersistProcessForm(
        &userIdent,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        &data.processForm
    );

    let value;
    if result.is_err() {
        value = PersistData {
            data: None,
            error: Some(result.err().unwrap()),
        };
    } else {
        value = result.ok().unwrap();
    }

    let error = value.error;
    Ok(Json(error))
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistRecursiveProcessForm", format = "json", data = "<process>")]
pub fn persistRecursiveProcessForm(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    process: Json<WrapupRecursiveProcess>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0.2.to_string();
    let data: WrapupRecursiveProcess = process.into_inner();
    let result = processPersistRecursiveProcessForm(
        &userIdent,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        &data.childForm
    );

    let value;
    if result.is_err() {
        value = PersistData {
            data: None,
            error: Some(result.err().unwrap()),
        };
    } else {
        value = result.ok().unwrap();
    }

    let error = value.error;
    Ok(Json(error))
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistRecursiveProcessForm", format = "json", data = "<process>")]
pub fn persistRecursiveProcessForm(
    process: Json<WrapupRecursiveProcess>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;
    let data: WrapupRecursiveProcess = process.into_inner();
    let result = processPersistRecursiveProcessForm(
        &userIdent,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        &data.childForm
    );

    let value;
    if result.is_err() {
        value = PersistData {
            data: None,
            error: Some(result.err().unwrap()),
        };
    } else {
        value = result.ok().unwrap();
    }

    let error = value.error;
    Ok(Json(error))
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    key: Result<
        crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken<'_>,
        NetworkResponse
    >,
    patient: Json<WrapupPatient>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0.2.to_string();
    let data: WrapupPatient = patient.into_inner();
    let result = processPersistPatient(&userIdent, data.isNew, data.patient);

    let value;
    if result.is_err() {
        value = PersistData {
            data: None,
            error: Some(result.err().unwrap()),
        };
    } else {
        value = result.ok().unwrap();
    }

    let error = value.error;
    Ok(Json(error))
}

#[cfg(feature = "no_login_required")]
#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    patient: Json<WrapupPatient>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;
    let data: WrapupPatient = patient.into_inner();
    let result = processPersistPatient(&userIdent, data.isNew, data.patient);

    let value;
    if result.is_err() {
        value = PersistData {
            data: None,
            error: Some(result.err().unwrap()),
        };
    } else {
        value = result.ok().unwrap();
    }

    let error = value.error;
    Ok(Json(error))
}
