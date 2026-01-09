//! # Rest API Definitions for UserApi
//!
//! This module defines the REST API endpoints for the UserApi service, using the Rocket framework.
//! It provides endpoints for authentication, authorization, data retrieval, and persistence operations
//! related to patients, processes, forms, and logging. The API supports both normal and UX testing modes
//! via conditional compilation using the `no_ux_testing` and `ux_testing` features.
//!
//! ## Features
//! - **Authentication & Authorization:** Endpoints for login, logout, and redirection after authentication.
//! - **Data Retrieval:** Endpoints to fetch version info, patient lists, process lists, forms, and view data.
//! - **Data Persistence:** Endpoints to persist logs, process templates, process forms, and patient data.
//! - **Testing Support:** Special endpoints and behaviors for UX testing, enabled via feature flags.
//! - **OpenAPI Integration:** Many endpoints are annotated for OpenAPI documentation generation.
//!
//! ## Key Types and Structures
//! - `QuerySearch`: Struct for query parameters in test endpoints (enabled with `no_ux_testing`).
//! - `LogMessageFromUi`: Struct for logging messages from the UI.
//!
//! ## Conditional Compilation
//! - Endpoints and logic are conditionally compiled based on the `no_ux_testing` and `ux_testing` features
//!   to support different behaviors in production and testing environments.
//!
//! ## Endpoint Overview
//! - `GET /version`: Returns backend version information.
//! - `GET /authorize/<cookie>`: Handles user authorization and redirection.
//! - `POST /redirect`: Handles login redirection and session management.
//! - `GET /getLoginUrl`, `GET /getLogoutUrl`, `GET /getlogout`: Authentication-related endpoints.
//! - `GET /getTableRowCount`, `GET /getPatientList`, `GET /getProcessListById`, etc.: Data retrieval endpoints.
//! - `POST /persistLogFromUi`, `POST /persistProcessTemplate`, `POST /persistProcessForm`, `POST /persistPatient`: Data persistence endpoints.
//!
//! ## Helper Functions
//! - `verifyValidTable`: Validates table names in queries.
//! - `redirectToApiCall`: Redirects test endpoints to their corresponding API calls.
//!
//! ## Usage
//! This module is intended to be mounted as part of a Rocket application and relies on several
//! internal modules for business logic, authentication, and configuration.
//!
//! ## Note
//! - Many endpoints have both normal and UX testing variants, controlled by feature flags.
//! - Some endpoints are excluded from OpenAPI documentation as they are used internally.
use crate::{
    ApiHelper::{
        ApiCalls::{
            getProcessListByTemplate, processGetFormByFormId, processGetPatientList,
            processGetProcessById, processGetProcessListByPatientId, processGetTableCount,
            processGetTemplateForm, processGetTemplateProcess, processGetViewByProcessId,
            processGetViewByProcessIdRowCount, processLoader, processPersistPatient,
            processPersistProcessForm,
        },
        EntityWrapper::{WrapupPatient::WrapupPatient, WrapupProcess::WrapupProcess},
        RequestGuards::{NetworkResponse::NetworkResponse, Redirector::Redirector},
    },
    RestApi::LogFromUx,
};
use rocket::{get, options, post, serde::json::Json};
use rocket_okapi::openapi;
use schemars::JsonSchema;
use std::process::Command;
use Common::{
    Database::UriQueryKey,
    Helper::Functions::{getHomeDir, to_static_str},
    Logging::Logger::Log,
    Net::getUrlQueryValueByKey,
};
use Entities::Data::{
    Error::ErrorData, FormCore::Form, PatientCore::PatientCore, PersistCore::PersistData,
    ProcessCore::Process, ViewByProcessCore::ViewByPatient,
};
use Infrastructure::{Datasource::VerifiedTables, MainSetup::MainConfigFactory};

#[derive(Default, rocket::form::FromForm, JsonSchema)]
pub struct QuerySearch {
    pub(crate) testparams: String,
}

fn verifyValidTable(query: &'static str) -> Result<(), NetworkResponse> {
    let tablename = Common::Net::getUrlQueryValueByKey(
        query,
        &Common::Database::UriQueryKey::Table.to_string(),
    );

    let result;
    if let Some(name) = tablename.as_ref() {
        let tableResult = name.to_uppercase().parse::<VerifiedTables>();
        let table = match tableResult {
            Ok(VerifiedTables::PATIENTS) => Ok(()),
            _ => Err(NetworkResponse::BadRequest(
                "Only 'patients' table is supported for this operation".to_string(),
            )),
        };
        result = table;
    } else {
        result = Err(NetworkResponse::BadRequest(
            "Table name is missing for this operation".to_string(),
        ));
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
    rocket::response::Redirect::to(format!(
        "{}/{}?query={}",
        baseUrlExtension,
        extractFunctionNameFromTest(functionName),
        encoded.to_string()
    ))
}

////////////////////////////////////////////////////////////////////////////////////////

#[options("/<_..>")]
pub fn all_options() {}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[get("/version")]
pub fn getVersion(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
) -> Result<String, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    let backendService = format!("{}/target/release/BackendSrv", getHomeDir());
    let output = Command::new(backendService)
        .arg("-V")
        .output()
        .unwrap_or_else(|e| panic!("failed to execute backend service: {}", e));

    let version = String::from_utf8(output.stdout).unwrap();
    Ok(version)
}

#[cfg(feature = "ux_testing")]
#[get("/version")]
pub fn getVersion() -> String {
    let backendService = format!("{}/target/release/BackendSrv", getHomeDir());
    let output = Command::new(backendService)
        .arg("-V")
        .output()
        .unwrap_or_else(|e| panic!("failed to execute backend service: {}", e));

    let version = String::from_utf8(output.stdout).unwrap();
    version
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[get("/authorize/<cookie>")]
pub fn getAuthorize(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    cookie: &str,
) -> Result<Redirector, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let _ = cookie;
    let mainConfig = MainConfigFactory::getConfig();
    let firstname = urlencoding::encode(token.0 .1 .1 .0).to_string();
    let lastname = urlencoding::encode(token.0 .1 .1 .1).to_string();

    let url = format!(
        "{}?firstName={}&lastName={}",
        mainConfig.redirectafterlogin, &firstname, &lastname
    );

    Ok(Redirector::to(url))
}

#[cfg(feature = "no_ux_testing")]
#[post("/redirect", format = "form", data = "<id_token>")]
pub fn getRedirect(id_token: &str, cookies: &rocket::http::CookieJar<'_>) -> Redirector {
    let mainConfig = MainConfigFactory::getConfig();
    let mut redirectUri = mainConfig.redirectafterlogin;
    redirectUri = format!("{}?firstName=undefined&lastName=undefined", redirectUri);

    let cookie = crate::ApiHelper::RequestGuards::JwTokenManager::JwTokenFactory::Login(
        id_token,
        cookies,
        &mainConfig.oiaudienceid,
    );

    if cookie.is_some() {
        let regex = r"(S-\d(?:-\d+)+)(?:(?:;|%3B)([^;]*?))?(?:;|$)";

        let mut encodedSessionId = String::new();
        let re = regex::Regex::new(
            &(format!(r"\b{}={}", Common::User::SESSIONID.to_lowercase(), regex)),
        )
        .unwrap();

        let c = urlencoding::decode(cookie.as_ref().unwrap())
            .unwrap()
            .to_string();

        if let Some(caps) = re.captures(&c) {
            let id = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            if !id.is_empty() {
                encodedSessionId = urlencoding::encode(id).to_string();
            }
            Common::Logging::Logger::Log::Dump(
                "Some other ID is found in cookie",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Warn,
                &[],
            );
        }

        if encodedSessionId.is_empty() {
            let tmpCookie = format!(r"{}={}", Common::User::SESSIONID.to_lowercase(), &c);
            if let Some(caps) = re.captures(&tmpCookie) {
                let id = caps.get(1).map(|m| m.as_str()).unwrap_or("");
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
                Common::Helper::Functions::to_static_str(format!("/{}", encodedSessionId)),
            );

            if uri.is_ok() {
                redirectUri = format!("{}{}", mainConfig.authorize, uri.as_ref().unwrap());
            }
        }
    }

    Redirector::to(redirectUri)
}

#[cfg(feature = "no_ux_testing")]
#[openapi]
#[get("/getLoginUrl")]
pub fn getLoginUrl(_key: crate::ApiHelper::RequestGuards::ApiKey::ApiKey<'_>) -> Json<String> {
    Json(
        crate::ApiHelper::RequestGuards::UserAuthorization::UserAuthorization::loginurl()
            .to_string(),
    )
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)]
#[get("/getLoginUrl")]
pub fn getLoginUrl() -> Redirector {
    let mainConfig = MainConfigFactory::getConfig();
    let firstname = "UX";
    let lastname = "TESTING";

    let url = format!(
        "{}?firstName={}&lastName={}",
        mainConfig.redirectafterlogin, &firstname, &lastname
    );

    Redirector::to(url)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi]
#[get("/getLogoutUrl")]
pub fn getLogoutUrl(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
) -> Result<Json<String>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    Ok(Json(
        crate::ApiHelper::RequestGuards::UserAuthorization::UserAuthorization::logouturl()
            .to_string(),
    ))
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi]
#[get("/getlogout")]
pub fn getLogout(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    cookies: &rocket::http::CookieJar<'_>,
) -> Result<(), NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let mainConfig = MainConfigFactory::getConfig();
    crate::ApiHelper::RequestGuards::JwTokenManager::JwTokenFactory::Logout(
        token.0 .0 .1,
        cookies,
        &mainConfig.oiaudienceid,
    );
    Ok(())
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}[&filter=<base64 encoded filter JSON>]")]
#[get("/getTableRowCountTest?<query..>")]
pub fn getTableRowCountTest(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "ux_testing")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getTableRowCountTest?<query..>")]
pub fn getTableRowCountTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getTableRowCount?<query..>")]
pub fn getTableRowCount(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        verifyValidTable(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Table row count parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let userIdent = token.0 .0 .0.to_string();
    let result = processGetTableCount(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getTableRowCount?<query..>")]
pub fn getTableRowCount(query: Option<String>) -> Result<Json<Option<u32>>, NetworkResponse> {
    if query.is_some() {
        verifyValidTable(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Table row count parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;

    let result = processGetTableCount(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}[&filter=<base64 encoded filter JSON>]")]
#[get("/getPatientListTest?<query..>")]
pub fn getPatientListTest(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "ux_testing")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getPatientListTest?<query..>")]
pub fn getPatientListTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally]
#[get("/getPatientList?<query>")]
pub fn getPatientList(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        verifyValidTable(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Patient list parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let userIdent = token.0 .0 .0.to_string();
    let result = processGetPatientList(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally]
#[get("/getPatientList?<query>")]
pub fn getPatientList(
    query: Option<String>,
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    if query.is_some() {
        verifyValidTable(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Patient list parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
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

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(tag = "Query: template=(true/false)[&pid={None/patientId}]")]
#[get("/getProcessListByIdTest?<query..>")]
pub fn getProcessListByIdTest(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "ux_testing")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getProcessListByIdTest?<query..>")]
pub fn getProcessListByIdTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessListById?<query..>")]
pub fn getProcessListById(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Process list parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter);

        let ref isTemplateStr = getUrlQueryValueByKey(uri, &UriQueryKey::Template.to_string())
            .ok_or_else(|| {
                NetworkResponse::BadRequest("Missing template flag parameter".to_string())
            })?;

        let isTemplate = isTemplateStr.parse::<bool>().or_else(|_s| {
            Err(NetworkResponse::BadRequest(
                "Wrong template flag value ".to_string(),
            ))
        })?;

        let result;
        if isTemplate {
            result = getProcessListByTemplate();
        } else {
            let ref id =
                getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(|| {
                    NetworkResponse::BadRequest("Missing patient ID parameter".to_string())
                })?;

            result = processGetProcessListByPatientId(id);
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessListById?<query..>")]
pub fn getProcessListById(
    query: Option<String>,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Process list parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter);

        let ref isTemplateStr = getUrlQueryValueByKey(uri, &UriQueryKey::Template.to_string())
            .ok_or_else(|| {
                NetworkResponse::BadRequest("Missing template flag parameter".to_string())
            })?;

        let isTemplate = isTemplateStr.parse::<bool>().or_else(|_s| {
            Err(NetworkResponse::BadRequest(
                "Wrong template flag value ".to_string(),
            ))
        })?;

        let result;
        if isTemplate {
            result = getProcessListByTemplate();
        } else {
            let ref id =
                getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(|| {
                    NetworkResponse::BadRequest("Missing patient ID parameter".to_string())
                })?;

            result = processGetProcessListByPatientId(id);
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}")]
#[get("/getProcessByIdTest?<query..>")]
pub fn getProcessByIdTest(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "ux_testing")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessByIdTest?<query..>")]
pub fn getProcessByIdTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessById?<query..>")]
pub fn getProcessById(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Process parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter);

        let ref isTemplateStr = getUrlQueryValueByKey(uri, &UriQueryKey::Template.to_string())
            .ok_or_else(|| {
                NetworkResponse::BadRequest("Missing template flag parameter".to_string())
            })?;

        let isTemplate = isTemplateStr.parse::<bool>().or_else(|_s| {
            Err(NetworkResponse::BadRequest(
                "Wrong template flag value ".to_string(),
            ))
        })?;

        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string())
            .ok_or_else(|| NetworkResponse::BadRequest("Missing ID parameter".to_string()))?;

        let result;
        if isTemplate {
            result = processGetTemplateProcess(id); // processId is meant
        } else {
            result = processGetProcessById(id); // processValueId is meant
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessById?<query..>")]
pub fn getProcessById(query: Option<String>) -> Result<Json<Option<Process>>, NetworkResponse> {
    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Process parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter);

        let ref isTemplateStr = getUrlQueryValueByKey(uri, &UriQueryKey::Template.to_string())
            .ok_or_else(|| {
                NetworkResponse::BadRequest("Missing template flag parameter".to_string())
            })?;

        let isTemplate = isTemplateStr.parse::<bool>().or_else(|_s| {
            Err(NetworkResponse::BadRequest(
                "Wrong template flag value ".to_string(),
            ))
        })?;

        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string())
            .ok_or_else(|| NetworkResponse::BadRequest("Missing ID parameter".to_string()))?;

        let result;
        if isTemplate {
            result = processGetTemplateProcess(id); // processId is meant
        } else {
            result = processGetProcessById(id); // processValueId is meant
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}")]
#[get("/getFormByIdTest?<query..>")]
pub fn getFormByIdTest(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "ux_testing")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getFormByIdTest?<query..>")]
pub fn getFormByIdTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getFormById?<query..>")]
pub fn getFormById(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter);

        let ref isTemplateStr = getUrlQueryValueByKey(uri, &UriQueryKey::Template.to_string())
            .ok_or_else(|| {
                NetworkResponse::BadRequest("Missing template flag parameter".to_string())
            })?;

        let isTemplate = isTemplateStr.parse::<bool>().or_else(|_s| {
            Err(NetworkResponse::BadRequest(
                "Wrong template flag value ".to_string(),
            ))
        })?;

        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string())
            .ok_or_else(|| NetworkResponse::BadRequest("Missing ID parameter".to_string()))?;

        let ref formId = getUrlQueryValueByKey(uri, &UriQueryKey::FId.to_string())
            .ok_or_else(|| NetworkResponse::BadRequest("Missing form ID parameter".to_string()))?;

        let result;

        if isTemplate {
            result = processGetTemplateForm(id, formId); // processId is meant
        } else {
            result = processGetFormByFormId(id, formId); // processValueId is meant
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getFormById?<query..>")]
pub fn getFormById(query: Option<String>) -> Result<Json<Option<Form>>, NetworkResponse> {
    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let mut returnData = Json(None);

    if let Some(filter) = query {
        let uri = to_static_str(filter);

        let ref isTemplateStr = getUrlQueryValueByKey(uri, &UriQueryKey::Template.to_string())
            .ok_or_else(|| {
                NetworkResponse::BadRequest("Missing template flag parameter".to_string())
            })?;

        let isTemplate = isTemplateStr.parse::<bool>().or_else(|_s| {
            Err(NetworkResponse::BadRequest(
                "Wrong template flag value ".to_string(),
            ))
        })?;

        let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string())
            .ok_or_else(|| NetworkResponse::BadRequest("Missing ID parameter".to_string()))?;

        let ref formId = getUrlQueryValueByKey(uri, &UriQueryKey::FId.to_string())
            .ok_or_else(|| NetworkResponse::BadRequest("Missing form ID parameter".to_string()))?;

        let result;

        if isTemplate {
            result = processGetTemplateForm(id, formId); // processId is meant
        } else {
            result = processGetFormByFormId(id, formId); // processValueId is meant
        }

        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]")]
#[get("/getViewByProcessIdRowCountTest?<query..>")]
pub fn getViewByProcessIdRowCountTest(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "ux_testing")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getViewByProcessIdRowCountTest?<query..>")]
pub fn getViewByProcessIdRowCountTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessIdRowCount?<query..>")]
pub fn getViewByProcessIdRowCount(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        verifyValidTable(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Table row count parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let userIdent = token.0 .0 .0.to_string();
    let result = processGetViewByProcessIdRowCount(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessIdRowCount?<query..>")]
pub fn getViewByProcessIdRowCount(
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
    if query.is_some() {
        verifyValidTable(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Table row count parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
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

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(tag = "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]")]
#[get("/getViewByProcessIdTest?<query..>")]
pub fn getViewByProcessIdTest(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[cfg(feature = "ux_testing")]
#[function_name::named]
#[openapi(skip = true)]
#[get("/getViewByProcessIdTest?<query..>")]
pub fn getViewByProcessIdTest(query: Option<QuerySearch>) -> rocket::response::Redirect {
    redirectToApiCall(function_name!(), query)
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessId?<query..>")]
pub fn getViewByProcessId(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<ViewByPatient>>>, NetworkResponse> {
    //) -> Result<Json<Option<ViewByProcess>>, NetworkResponse> { GKO
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    if query.is_some() {
        verifyValidTable(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let userIdent = token.0 .0 .0.to_string();
    let result = processGetViewByProcessId(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        //Ok(data) => Json(Some(data.first().unwrap().clone())), GKO
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessId?<query..>")]
pub fn getViewByProcessId(
    query: Option<String>,
) -> Result<Json<Option<Vec<ViewByPatient>>>, NetworkResponse> {
    //) -> Result<Json<Option<ViewByProcess>>, NetworkResponse> { GKO

    if query.is_some() {
        verifyValidTable(to_static_str(query.as_ref().unwrap().clone()))?;
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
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

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi]
#[post("/persistLogFromUi", format = "json", data = "<message>")]
pub fn persistLogFromUi(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    message: Json<LogFromUx>,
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
            &[&format!("Wrong log level: {}", &logObjects.logLevel)],
        );
    } else {
        if logObjects.action.is_some() {
            let logMessage = format!(
                "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{} ({} {})\x1b[0m - Action: \x1b[33m{}\x1b[0m",
                token.0 .1 .0,
                token.0 .1 .1 .0,
                token.0 .1 .1 .1,
                logObjects.action.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage],
            );
        }

        if logObjects.element.is_some() {
            let logMessage = format!(
                "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{} ({} {})\x1b[0m - Element: \x1b[33m{}\x1b[0m",
                token.0 .1 .0,
                token.0 .1 .1 .0,
                token.0 .1 .1 .1,
                logObjects.element.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage],
            );
        }

        if logObjects.message.is_some() {
            let logMessage = format!(
                "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{} ({} {})\x1b[0m - Message: \x1b[33m{}\x1b[0m",
                token.0 .1 .0,
                token.0 .1 .1 .0,
                token.0 .1 .1 .1,
                logObjects.message.as_ref().unwrap()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage],
            );
        }

        if logObjects.logObject.is_some() {
            let logMessage = format!(
                "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{} ({} {})\x1b[0m - Object: \x1b[33m{}\x1b[0m",
                token.0 .1 .0,
                token.0 .1 .1 .0,
                token.0 .1 .1 .1,
                logObjects.logObject.as_ref().unwrap().to_string()
            );
            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
                levelFilter,
                &[&logMessage],
            );
        }
    }

    Ok(())
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)]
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
            &[&format!("Wrong log level: {}", &logObjects.logLevel)],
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
                &[&logMessage],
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
                &[&logMessage],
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
                &[&logMessage],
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
                &[&logMessage],
            );
        }
    }

    Ok(())
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi]
#[post("/persistProcessTemplate", format = "json", data = "<template>")]
pub fn persistProcessTemplate(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    template: Json<serde_json::Value>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0 .0 .0.to_string();
    let valueResult = serde_json::from_str(&template.to_string());
    let result = match valueResult {
        Ok(value) => processLoader(&userIdent, &value, true), // loads the template into database
        Err(e) => Some(ErrorData::new(
            &format!(
                "{} on {}.",
                "Failed to load file into database",
                chrono::Utc::now()
                    .format("%Y-%m-%dT%H:%M:%S UTC")
                    .to_string()
            ),
            Some(&e.to_string()),
        )),
    };

    Ok(Json(result))
}

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)]
#[post("/persistProcessTemplate", format = "json", data = "<template>")]
pub fn persistProcessTemplate(
    template: Json<serde_json::Value>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let mainConfig = MainConfigFactory::getConfig();
    let userIdent = mainConfig.systemuser;
    let valueResult = serde_json::from_str(&template.to_string());
    let result = match valueResult {
        Ok(value) => processLoader(&userIdent, &value, true), // loads the template into database
        Err(e) => Some(ErrorData::new(
            &format!(
                "{} on {}.",
                "Failed to load file into database",
                chrono::Utc::now()
                    .format("%Y-%m-%dT%H:%M:%S UTC")
                    .to_string()
            ),
            Some(&e.to_string()),
        )),
    };

    Ok(Json(result))
}

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi]
#[post("/persistProcessForm", format = "json", data = "<process>")]
pub fn persistProcessForm(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    process: Json<WrapupProcess>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0 .0 .0.to_string();
    let data: WrapupProcess = process.into_inner();
    let result = processPersistProcessForm(
        &userIdent,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        data.processForm,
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

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)]
#[post("/persistProcessForm", format = "json", data = "<process>")]
pub fn persistProcessForm(
    process: Json<WrapupProcess>,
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
        data.processForm,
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

#[cfg(feature = "no_ux_testing")]
#[function_name::named]
#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    key: Result<crate::ApiHelper::RequestGuards::JWToken::JwToken<'_>, NetworkResponse>,
    patient: Json<WrapupPatient>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    crate::RestApi::LogAuthorizedUser(function_name!(), &token);

    let userIdent = token.0 .0 .0.to_string();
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

#[cfg(feature = "ux_testing")]
#[openapi(skip = true)]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    patient: Json<WrapupPatient>,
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
