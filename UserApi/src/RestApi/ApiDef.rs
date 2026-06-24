/// This module defines the REST API endpoints for the EZF-Backend User API.
/// It provides endpoints for retrieving and persisting data related to patients, processes, forms, and views.
/// The endpoints are conditionally compiled based on the `login_required` and `no_login_required` features,
/// allowing for authentication-protected and open-access variants.
///
/// # Endpoints
///
/// - `getVersion`: Returns the backend service version.
/// - `getAuthorize`: Handles user authorization and redirects after login.
/// - `getRedirect`: Handles login redirection and session management.
/// - `getLoginUrl`: Returns the login URL or redirects for open access.
/// - `getLogoutUrl`: Returns the logout URL.
/// - `getLogout`: Handles user logout and session cleanup.
/// - `getTableRowCountTest` / `getTableRowCount`: Retrieves row count for a specified table.
/// - `getPatientListTest` / `getPatientList`: Retrieves a list of patients based on query parameters.
/// - `getProcessListByIdTest` / `getProcessListById`: Retrieves a list of processes by patient or template.
/// - `getProcessByIdTest` / `getProcessById`: Retrieves a specific process by ID or template.
/// - `getFormByIdTest` / `getFormById`: Retrieves a specific form by process and form ID.
/// - `getRecursiveFormListByIdTest` / `getRecursiveFormListById`: Retrieves recursive forms for a process.
/// - `getViewByProcessIdRowCountTest` / `getViewByProcessIdRowCount`: Retrieves row count for a process view.
/// - `getViewByProcessIdTest` / `getViewByProcessId`: Retrieves a view by process ID.
/// - `persistLogFromUi`: Persists log messages from the UI.
/// - `persistProcessTemplate`: Persists a process template to the database.
/// - `persistProcessForm`: Persists a process form to the database.
/// - `persistRecursiveProcessForm`: Persists a recursive process form to the database.
/// - `persistPatient`: Persists patient data to the database.
///
/// # Internal Helpers
///
/// - `table_validation`: Ensures only supported tables are used in certain operations.
/// - `extractFunctionNameFromTest`: Extracts the function name for test endpoints.
/// - `redirectToApiCall`: Redirects to the appropriate API call based on function name and query.
///
/// # Query Parameters
///
/// Most endpoints accept query parameters for filtering and identification, such as:
/// - `table`: Table name (e.g., "patients").
/// - `template`: Boolean flag for template operations.
/// - `pid`: Patient or process ID.
/// - `fid`: Form ID.
/// - `pfvid`: Parent form value ID.
/// - `filter`: Base64-encoded filter JSON.
///
/// # Authentication
///
/// Endpoints are split between those requiring authentication (`login_required`) and those that do not (`no_login_required`).
/// Authentication is handled via JWT tokens and session cookies.
///
/// # Logging
///
/// Logging is performed for user actions, element interactions, messages, and objects, with log levels determined dynamically.
///
/// # Error Handling
///
/// Errors are returned as `NetworkResponse` variants, with detailed messages for missing or invalid parameters.
///
/// # OpenAPI Integration
///
/// Endpoints are annotated for OpenAPI documentation where appropriate, with some internal endpoints skipped from documentation.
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
use rust_embed::{ RustEmbed };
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
use rocket::response::content::RawHtml;

#[derive(RustEmbed)]
#[folder = "assets/"]
struct QueryAssets;

fn read_asset<'r, T: RustEmbed>(path: &str) -> Option<String> {
    T::get(path).and_then(|resource| { String::from_utf8(resource.data.into_owned()).ok() })
}

const REDIRECT_HTML: &str = "redirect.html";
const DEFAULT_INCLUDE_INACTIVES: bool = false;

#[derive(Default, rocket::form::FromForm, JsonSchema)]
pub struct QuerySearch {
    pub(crate) testparams: String,
}
#[derive(Debug, FromForm)]
pub struct FragmentParams {
    pub state: Option<String>,
    pub session_state: Option<String>,
    pub iss: Option<String>,
    pub access_token: Option<String>,
    pub token_type: Option<String>,
    pub expires_in: Option<u64>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}
#[derive(Clone, rocket::form::FromForm, JsonSchema)]
pub struct OidcConfig {
    pub keycloak_base: String, // z. B. "https://keycloak.example.com"
    pub realm: String, // z. B. "myrealm"
    pub client_id: String, // z. B. "my-rust-backend"
    pub client_secret: String, // aus Keycloak Client Credentials
    pub redirect_uri: String, // exakt wie in Keycloak konfiguriert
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>
) -> Result<String, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0.0.0), function_name!()]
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
#[function_name::named]
#[get("/authorize/<cookie>")]
pub fn getAuthorize(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    cookie: &str
) -> Result<Redirector, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let _ = cookie;
    let mainConfig = MainConfigFactory::getConfig();
    let firstname = urlencoding::encode(token.0.1.1.0).to_string();
    let lastname = urlencoding::encode(token.0.1.1.1).to_string();

    let url = format!(
        "{}?firstName={}&lastName={}",
        mainConfig.redirectafterlogin,
        &firstname,
        &lastname
    );

    Ok(Redirector::to(url))
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[get("/authorized")]
pub fn authorized() -> Result<Redirector, NetworkResponse> {
    let mainConfig = MainConfigFactory::getConfig();
    let firstname = urlencoding::encode("Georg").to_string();
    let lastname = urlencoding::encode("Kohnke").to_string();

    let url = format!(
        "{}?firstName={}&lastName={}",
        mainConfig.redirectafterlogin,
        &firstname,
        &lastname
    );

    Ok(Redirector::to(url))
}

#[cfg(feature = "login_required")]
#[get("/redirect")]
pub(crate) async fn redirect() -> RawHtml<String> {
    RawHtml(
        read_asset::<QueryAssets>(REDIRECT_HTML).unwrap_or_else(||
            "<p>Redirect HTML not found</p>".to_string()
        )
    )
}

#[cfg(feature = "login_required")]
#[post("/redirect/fragment", data = "<params>")]
pub(crate) async fn redirect_fragment(
    cookies: &rocket::http::CookieJar<'_>,
    params: rocket::form::Form<FragmentParams>
) -> Result<Redirector, NetworkResponse> {
    let params = params.into_inner();

    if let Some(error) = params.error {
        return Err(
            NetworkResponse::BadRequest(
                format!("Keycloak error: {}, description: {:?}", error, params.error_description)
            )
        );
    }

    let id_token = params.access_token.ok_or_else(|| {
        NetworkResponse::BadRequest("Missing access_token".to_string())
    })?;

    let state = params.state.ok_or_else(|| {
        NetworkResponse::BadRequest("Missing state".to_string())
    })?;

    let mainConfig = MainConfigFactory::getConfig();
    let mut redirectUri = mainConfig.redirectafterlogin;
    redirectUri = format!("{}?firstName=undefined&lastName=undefined", redirectUri);

    if !id_token.is_empty() && !state.is_empty() {
        let cookie = crate::ApiHelper::RequestGuards::JwTokenManager::JwTokenFactory::Login(
            &id_token,
            cookies,
            &mainConfig.oiaudienceid
        );

        let regex = r"(S-\d(?:-\d+)+)(?:(?:;|%3B)([^;]*?))?(?:;|$)";

        let mut encodedSessionId = String::new();
        let re = regex::Regex
            ::new(&format!(r"\b{}={}", Common::User::SESSIONID.to_lowercase(), regex))
            .unwrap();

        let c = urlencoding::decode(cookie.as_ref().unwrap()).unwrap().to_string();

        if let Some(caps) = re.captures(&c) {
            let id = caps
                .get(1)
                .map(|m| m.as_str())
                .unwrap_or("");
            if !id.is_empty() {
                encodedSessionId = urlencoding::encode(id).to_string();
            }
            Common::Logging::Logger::Log::Dump(
                "Some other ID is found in cookie",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Warn,
                &[]
            );
        }

        if encodedSessionId.is_empty() {
            let tmpCookie = format!(r"{}={}", Common::User::SESSIONID.to_lowercase(), &c);
            if let Some(caps) = re.captures(&tmpCookie) {
                let id = caps
                    .get(1)
                    .map(|m| m.as_str())
                    .unwrap_or("");
                if !id.is_empty() {
                    encodedSessionId = urlencoding::encode(id).to_string();
                }
            }
        }

        if encodedSessionId.is_empty() {
            encodedSessionId = urlencoding::encode(&c).to_string();
        }

        if !encodedSessionId.is_empty() {
            let uri = rocket::http::uri::Uri::parse::<rocket::http::uri::Origin>(
                Common::Helper::Functions::to_static_str(format!("/{}", encodedSessionId))
            );

            if uri.is_ok() {
                redirectUri = format!("{}{}", mainConfig.authorize, uri.as_ref().unwrap());
            }
        }
    }

    Ok(Redirector::to(redirectUri))
}

#[cfg(feature = "login_required")]
#[openapi]
#[get("/getLoginUrl")]
pub fn getLoginUrl(_key: crate::ApiHelper::RequestGuards::ApiKey::ApiKey<'_>) -> Json<String> {
    Json(
        crate::ApiHelper::RequestGuards::UserAuthorization::UserAuthorization
            ::loginurl()
            .to_string()
    )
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
#[openapi]
#[get("/getLogoutUrl")]
pub fn getLogoutUrl(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>
) -> Result<Json<String>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    Ok(
        Json(
            crate::ApiHelper::RequestGuards::UserAuthorization::UserAuthorization
                ::logouturl()
                .to_string()
        )
    )
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi]
#[get("/getlogout")]
pub fn getLogout(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    cookies: &rocket::http::CookieJar<'_>
) -> Result<(), NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let mainConfig = MainConfigFactory::getConfig();
    crate::ApiHelper::RequestGuards::JwTokenManager::JwTokenFactory::Logout(
        token.0.0.1,
        cookies,
        &mainConfig.oiaudienceid
    );
    Ok(())
}

#[cfg(feature = "login_required")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}[&filter=<base64 encoded filter JSON>]")]
#[get("/getTableRowCountTest?<query..>")]
pub fn getTableRowCountTest(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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

    let userIdent = token.0.0.0.to_string();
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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

    let userIdent = token.0.0.0.to_string();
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
        let ref userIdent = token.0.0.0.to_string();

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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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

        let ref userIdent = token.0.0.0.to_string();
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
        let ref userIdent = token.0.0.0.to_string();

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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
        let ref userIdent = token.0.0.0.to_string();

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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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

        let userIdent = token.0.0.0.to_string();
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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

    let userIdent = token.0.0.0.to_string();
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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

    let userIdent = token.0.0.0.to_string();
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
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
                token.0.1.0,
                token.0.1.1.0,
                token.0.1.1.1,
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
                token.0.1.0,
                token.0.1.1.0,
                token.0.1.1.1,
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
                token.0.1.0,
                token.0.1.1.0,
                token.0.1.1.1,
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
                token.0.1.0,
                token.0.1.1.0,
                token.0.1.1.1,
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    template: Json<serde_json::Value>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0.0.0.to_string();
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    process: Json<WrapupProcess>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0.0.0.to_string();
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    process: Json<WrapupRecursiveProcess>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0.0.0.to_string();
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
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    patient: Json<WrapupPatient>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0.0.0.to_string();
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
