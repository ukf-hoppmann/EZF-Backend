//! # Rest API Definitions for UserApi
//!
//! This module defines the REST API endpoints for the UserApi service, including authentication, authorization, data retrieval, and data persistence operations. The endpoints are implemented using the Rocket web framework and are annotated for OpenAPI documentation generation via `rocket_okapi`.
//!
//! ## Endpoints Overview
//!
//! - **Authentication & Authorization**
//!   - `/version`: Returns the backend service version.
//!   - `/authorize/<cookie>`: Handles user authorization and redirects after login.
//!   - `/redirect`: Handles login redirection and session management.
//!   - `/getLoginUrl`: Returns the login URL for authentication.
//!   - `/getLogoutUrl`: Returns the logout URL for the current session.
//!   - `/getlogout`: Logs out the current user and clears session cookies.
//!
//! - **Data Retrieval**
//!   - `/getTableRowCountTest` & `/getTableRowCount`: Retrieves the row count for a specified table.
//!   - `/getPatientListTest` & `/getPatientList`: Retrieves a list of patients based on query parameters.
//!   - `/getProcessListByIdTest` & `/getProcessListById`: Retrieves a list of processes by template or patient ID.
//!   - `/getProcessByIdTest` & `/getProcessById`: Retrieves a process by its ID or template status.
//!   - `/getFormByIdTest` & `/getFormById`: Retrieves a form by process and form ID.
//!   - `/getViewByProcessIdRowCountTest` & `/getViewByProcessIdRowCount`: Retrieves the row count for a view by process ID.
//!   - `/getViewByProcessIdTest` & `/getViewByProcessId`: Retrieves a view by process ID.
//!
//! - **Data Persistence**
//!   - `/persistLogFromUi/<level>`: Persists log messages from the UI at a specified log level.
//!   - `/persistProcessTemplate`: Persists a process template into the database.
//!   - `/persistProcessForm`: Persists a process form into the database.
//!   - `/persistPatient`: Persists patient data into the database.
//!
//! ## Internal Utilities
//!
//! - `verifyValidTable`: Ensures that only supported tables (e.g., "PATIENTS") are used in certain operations.
//! - `extractFunctionNameFromTest`: Utility to strip "Test" suffix from function names for routing.
//! - `redirectToApiCall`: Constructs a redirect URL for test endpoints.
//!
//! ## Structs
//!
//! - `QuerySearch`: Represents query parameters for search endpoints.
//!
//! ## Error Handling
//!
//! Most endpoints return a `Result<T, NetworkResponse>`, where `NetworkResponse` encapsulates error information for HTTP responses.
//!
//! ## Security
//!
//! Endpoints are protected using JWT tokens and API keys, with user identity and authorization checks performed before sensitive operations.
//!
//! ## OpenAPI Integration
//!
//! Endpoints are annotated with `#[openapi]` for automatic OpenAPI documentation generation. Some internal endpoints are skipped from documentation using `#[openapi(skip = true)]`.
//!
//! ## Logging
//!
//! User actions and API calls are logged using the application's logging infrastructure, with support for different log levels and structured log messages.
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
        RequestGuards::{
            ApiKey::ApiKey,
            JWToken::{JwToken, NetworkResponse},
            JwTokenManager::JwTokenFactory,
            Redirector::Redirector,
            UserAuthorization::UserAuthorization,
        },
    },
    RestApi::LogAuthorizedUser,
};
use function_name::named;
use rocket::{
    form::FromForm,
    get,
    http::{
        uri::{Origin, Uri},
        CookieJar,
    },
    options, post,
    serde::json::Json,
};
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
    Error::ErrorData, FormCore::Form, PatientCore::PatientCore, PersistFormCore::PersistFormData,
    PersistPatientCore::PersistPatientData, ProcessCore::Process, ViewByProcessCore::ViewByPatient,
};
use Infrastructure::{Datasource::VerifiedTables, MainSetup::MainConfigFactory};

#[derive(Default, FromForm, JsonSchema)]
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

#[named]
#[get("/version")]
pub fn getVersion(key: Result<JwToken<'_>, NetworkResponse>) -> Result<String, NetworkResponse> {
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

#[named]
#[get("/authorize/<cookie>")]
pub fn getAuthorize(
    key: Result<JwToken<'_>, NetworkResponse>,
    cookie: &str,
) -> Result<Redirector, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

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

#[post("/redirect", format = "form", data = "<id_token>")]
pub fn getRedirect(id_token: &str, cookies: &CookieJar<'_>) -> Redirector {
    let mainConfig = MainConfigFactory::getConfig();
    let mut redirectUri = mainConfig.redirectafterlogin;
    redirectUri = format!("{}?firstName=undefined&lastName=undefined", redirectUri);

    let cookie = JwTokenFactory::Login(id_token, cookies, &mainConfig.oiaudienceid);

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
            Log::Dump(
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
            let uri = Uri::parse::<Origin>(Common::Helper::Functions::to_static_str(format!(
                "/{}",
                encodedSessionId
            )));

            if uri.is_ok() {
                redirectUri = format!("{}{}", mainConfig.authorize, uri.as_ref().unwrap());
            }
        }
    }

    Redirector::to(redirectUri)
}

#[openapi]
#[get("/getLoginUrl")]
pub fn getLoginUrl(_key: ApiKey<'_>) -> Json<String> {
    Json(UserAuthorization::loginurl().to_string())
}

#[named]
#[openapi]
#[get("/getLogoutUrl")]
pub fn getLogoutUrl(
    key: Result<JwToken<'_>, NetworkResponse>,
) -> Result<Json<String>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

    Ok(Json(UserAuthorization::logouturl().to_string()))
}

#[named]
#[openapi]
#[get("/getlogout")]
pub fn getLogout(
    key: Result<JwToken<'_>, NetworkResponse>,
    cookies: &CookieJar<'_>,
) -> Result<(), NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

    let mainConfig = MainConfigFactory::getConfig();
    JwTokenFactory::Logout(token.0 .0 .1, cookies, &mainConfig.oiaudienceid);
    Ok(())
}

#[named]
#[openapi(tag = "Query: table={tablename}[&filter=<base64 encoded filter JSON>]")]
#[get("/getTableRowCountTest?<query..>")]
pub fn getTableRowCountTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getTableRowCount?<query..>")]
pub fn getTableRowCount(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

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

#[named]
#[openapi(tag = "Query: table={tablename}[&filter=<base64 encoded filter JSON>]")]
#[get("/getPatientListTest?<query..>")]
pub fn getPatientListTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally]
#[get("/getPatientList?<query>")]
pub fn getPatientList(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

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

#[named]
#[openapi(tag = "Query: template=(true/false)[&pid={None/patientId}]")]
#[get("/getProcessListByIdTest?<query..>")]
pub fn getProcessListByIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessListById?<query..>")]
pub fn getProcessListById(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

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

#[named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}")]
#[get("/getProcessByIdTest?<query..>")]
pub fn getProcessByIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getProcessById?<query..>")]
pub fn getProcessById(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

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

#[named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}")]
#[get("/getFormByIdTest?<query..>")]
pub fn getFormByIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getFormById?<query..>")]
pub fn getFormById(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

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

#[named]
#[openapi(tag = "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]")]
#[get("/getViewByProcessIdRowCountTest?<query..>")]
pub fn getViewByProcessIdRowCountTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessIdRowCount?<query..>")]
pub fn getViewByProcessIdRowCount(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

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

#[named]
#[openapi(tag = "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]")]
#[get("/getViewByProcessIdTest?<query..>")]
pub fn getViewByProcessIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;
    Ok(redirectToApiCall(function_name!(), query))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/getViewByProcessId?<query..>")]
pub fn getViewByProcessId(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<ViewByPatient>>>, NetworkResponse> {
    //) -> Result<Json<Option<ViewByProcess>>, NetworkResponse> { GKO
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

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

//////////////////////
//// persist endpoints
///

#[named]
#[openapi]
#[post("/persistLogFromUi/<level>", format = "json", data = "<message>")]
pub fn persistLogFromUi(
    key: Result<JwToken<'_>, NetworkResponse>,
    level: &str,
    message: Json<String>,
) -> Result<(), NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

    let mut levelFilter = match Log::GetLevel(&level.to_lowercase()) {
        Some(levelFilter) => levelFilter,
        None => log::LevelFilter::Off,
    };

    let mut logMessage = format!(
        "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{} ({} {})\x1b[0m - {}",
        token.0 .1 .0, token.0 .1 .1 .0, token.0 .1 .1 .1, message.0
    );

    if levelFilter == log::LevelFilter::Off {
        levelFilter = log::LevelFilter::Error;
        logMessage = format!("Wrong log level: {}", level);
    }

    Common::Logging::Logger::Log::Dump(
        "{}",
        Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
        levelFilter,
        &[&logMessage],
    );

    Ok(())
}

#[named]
#[openapi]
#[post("/persistProcessTemplate", format = "json", data = "<template>")]
pub fn persistProcessTemplate(
    key: Result<JwToken<'_>, NetworkResponse>,
    template: Json<serde_json::Value>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

    let username = token.0 .0 .0.to_string();
    let valueResult = serde_json::from_str(&template.to_string());
    let result = match valueResult {
        Ok(value) => processLoader(&username, &value, true), // loads the template into database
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

#[named]
#[openapi]
#[post("/persistProcessForm", format = "json", data = "<process>")]
pub fn persistProcessForm(
    key: Result<JwToken<'_>, NetworkResponse>,
    process: Json<WrapupProcess>,
) -> Result<Json<PersistFormData>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

    let username = token.0 .0 .0.to_string();
    let data: WrapupProcess = process.into_inner();
    let result = processPersistProcessForm(
        &username,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        data.processForm,
    );

    let value;
    if result.is_err() {
        value = PersistFormData {
            form: None,
            error: Some(result.err().unwrap()),
        };
    } else {
        value = result.ok().unwrap();
    }

    Ok(Json(value))
}

#[named]
#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    key: Result<JwToken<'_>, NetworkResponse>,
    patient: Json<WrapupPatient>,
) -> Result<Json<PersistPatientData>, NetworkResponse> {
    let token = key?;
    LogAuthorizedUser(function_name!(), &token);

    let username = token.0 .0 .0.to_string();
    let data: WrapupPatient = patient.into_inner();
    let result = processPersistPatient(&username, data.isNew, data.patient);

    let value;
    if result.is_err() {
        value = PersistPatientData {
            patient: None,
            error: Some(result.err().unwrap()),
        };
    } else {
        value = result.ok().unwrap();
    }

    Ok(Json(value))
}
