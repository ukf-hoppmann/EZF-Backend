//! # UiApi
//!
//! This module provides REST API endpoints for the User API, handling authentication, authorization, logging, and CRUD operations for patients and processes.
//!
//! ## Endpoints
//!
//! - `all_options`: Handles HTTP OPTIONS requests for CORS preflight.
//! - `getVersion`: Returns the current version of the application.
//! - `getAuthorize`: Handles user authorization and redirects after login.
//! - `getRedirect`: Handles redirection after login with an ID token.
//! - `logMessageFromUi`: Receives and logs messages from the UI with a specified log level.
//! - `getLoginUrl`: Returns the login URL for authentication.
//! - `getLogoutUrl`: Returns the logout URL for authentication.
//! - `getLogout`: Logs out the user and clears authentication cookies.
//! - `getPatientList`: Retrieves the list of patients.
//! - `getTemplateProcessList`: Retrieves the list of template processes.
//! - `getTemplateProcess`: Retrieves a specific template process by its ID.
//! - `getTemplateForm`: Retrieves a specific template form by process and form ID.
//! - `getProcessListByPatientId`: Retrieves the list of processes for a given patient ID.
//! - `getProcessByProcessValueId`: Retrieves a process by its process value ID.
//! - `getFormByProcessValueId`: Retrieves a form by process value ID and form ID.
//! - `getProcessById`: Retrieves a process by ID, either as a template or a patient-specific process.
//! - `getFormById`: Retrieves a form by ID, either as a template or a patient-specific form.
//! - `persistProcessForm`: Persists a process form (create or update).
//! - `persistPatient`: Persists a patient (create or update).
//!
//! ## Authentication
//!
//! Most endpoints require a valid JWT token for authentication, provided via the `JwToken` request guard. Some endpoints use an API key.
//!
//! ## Logging
//!
//! Each endpoint logs the user identity and function name for auditing and debugging purposes.
//!
//! ## Error Handling
//!
//! Endpoints return a `NetworkResponse` error type on failure, or the expected data wrapped in a `Result` on success.
//!
//! ## Dependencies
//!
//! - Uses Rocket for HTTP routing and request handling.
//! - Uses Rocket Okapi for OpenAPI documentation.
//! - Uses Serde for JSON serialization/deserialization.
//! - Relies on internal modules for business logic, authentication, and logging.
use crate::ApiHelper::{
    ApiCalls::{
        getProcessListByTemplate, processGetFormByFormId, processGetPatientList,
        processGetProcessById, processGetProcessListByPatientId, processGetTemplateForm,
        processGetTemplateProcess, processPersistPatient, processPersistProcessForm,
    },
    EntityWrapper::{WrapupPatient::WrapupPatient, WrapupProcess::WrapupProcess},
    RequestGuards::{
        ApiKey::ApiKey,
        JWToken::{JwToken, NetworkResponse},
        JwTokenManager::JwTokenFactory,
        Redirector::Redirector,
        UserAuthorization::UserAuthorization,
    },
};
use function_name::named;
use rocket::{
    get,
    http::{
        uri::{Origin, Uri},
        CookieJar,
    },
    options, post,
    serde::json::Json,
};
use rocket_okapi::openapi;
use std::process::Command;
use Common::{Helper::Functions::getHomeDir, Logging::Logger::Log};
use Entities::Data::{
    Error::ErrorData, FormCore::Form, PatientCore::PatientCore, ProcessCore::Process,
};
use Infrastructure::MainSetup::MainConfigFactory;

#[options("/<_..>")]
pub fn all_options() {}

// #[named]
// #[openapi]
// #[get("/api/<caller>?<parameters..>")]
// pub fn callFunction(
//     key: Result<JwToken<'_>, NetworkResponse>,
//     caller: &str,
//     parameters: Option<&str>,
// ) -> Result<Json<Option<String>>, NetworkResponse> {
//     let token = key?;
//     Common::Logging::Logger::Log::Dump(
//         "User identity {} for rest api function: {}",
//         Common::Logging::LogConstants::LOGGERDEF,
//         log::LevelFilter::Debug,
//         &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
//     );

//     let apiFunctionCaller = caller
//         .to_uppercase()
//         .parse::<crate::ApiHelper::RequestGuards::Urls::ApiUrlFunctionCaller>()
//         .unwrap();

//     match apiFunctionCaller {
//         crate::ApiHelper::RequestGuards::Urls::ApiUrlFunctionCaller::VERSION => {
//             let version_result = getVersion(Ok(token)).unwrap();
//             return Ok(Json(Some(version_result)));
//         } //_ => unreachable!(),
//     }

//     //Ok(Json(None))
// }

#[named]
#[get("/version")]
pub fn getVersion(key: Result<JwToken<'_>, NetworkResponse>) -> Result<String, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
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
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let _ = cookie;
    let mainConfig = MainConfigFactory::getConfig();
    Ok(Redirector::to(mainConfig.redirectafterlogin))
}

#[post("/redirect", format = "form", data = "<id_token>")]
pub fn getRedirect(id_token: &str, cookies: &CookieJar<'_>) -> Redirector {
    let mainConfig = MainConfigFactory::getConfig();
    let cookie = JwTokenFactory::Login(id_token, cookies, &mainConfig.oiaudienceid);
    if cookie.is_none() {
        return Redirector::to(mainConfig.redirectafterlogin);
    }

    let mut url = format!("/{}", cookie.unwrap());

    let uri = Uri::parse::<Origin>(Common::Helper::Functions::to_static_str(url));
    url = mainConfig.authorize + &uri.unwrap().to_string();
    Redirector::to(url)
}

#[named]
#[openapi]
#[post("/uilog/<level>", format = "json", data = "<message>")]
pub fn logMessageFromUi(
    key: Result<JwToken<'_>, NetworkResponse>,
    level: &str,
    message: Json<String>,
) -> Result<(), NetworkResponse> {
    let token = key?;

    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let mut levelFilter = match Log::GetLevel(&level.to_lowercase()) {
        Some(levelFilter) => levelFilter,
        None => log::LevelFilter::Off,
    };

    let mut logMessage = format!(
        "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{}\x1b[0m - {}",
        token.0 .0.split_once(',').unwrap().0,
        message.0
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
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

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
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let mainConfig = MainConfigFactory::getConfig();
    JwTokenFactory::Logout(token.0 .1, cookies, &mainConfig.oiaudienceid);
    Ok(())
}

/*
    This Api endpoint is used to get the patient list
*/
#[named]
#[openapi]
#[get("/getPatientList")]
pub fn getPatientList(
    key: Result<JwToken<'_>, NetworkResponse>,
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let userIdent = token.0 .0.to_string();
    let result = processGetPatientList(&userIdent, None);
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

///////////////////////////////////////////
//////// Process related endpoints ////////
///////////////////////////////////////////

//////////////////////
//// Without patientId
#[named]
#[openapi]
#[get("/getTemplateProcessList")]
pub fn getTemplateProcessList(
    key: Result<JwToken<'_>, NetworkResponse>,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let result = getProcessListByTemplate();
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

#[named]
#[openapi]
#[get("/getTemplateProcess/<processId>")]
pub fn getTemplateProcess(
    key: Result<JwToken<'_>, NetworkResponse>,
    processId: &str,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let result = processGetTemplateProcess(processId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

#[named]
#[openapi]
#[get("/getTemplateForm/<processId>/<formId>")]
pub fn getTemplateForm(
    key: Result<JwToken<'_>, NetworkResponse>,
    processId: &str,
    formId: &str,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let result = processGetTemplateForm(processId, formId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

///////////////////
//// With patientId
#[named]
#[openapi]
#[get("/getProcessListByPatientId/<patientId>")]
pub fn getProcessListByPatientId(
    key: Result<JwToken<'_>, NetworkResponse>,
    patientId: &str,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let result = processGetProcessListByPatientId(patientId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

#[named]
#[openapi]
#[get("/getProcessByProcessValueId/<processValueId>")]
pub fn getProcessByProcessValueId(
    key: Result<JwToken<'_>, NetworkResponse>,
    processValueId: &str,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let result = processGetProcessById(processValueId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

#[named]
#[openapi]
#[get("/getFormByProcessValueId/<processValueId>/<formId>")]
pub fn getFormByProcessValueId(
    key: Result<JwToken<'_>, NetworkResponse>,
    processValueId: &str,
    formId: &str,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let result = processGetFormByFormId(processValueId, formId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

/// Combined endpoints
///
#[named]
#[openapi]
#[get("/getProcessById/<isTemplate>/<id>")]
pub fn getProcessById(
    key: Result<JwToken<'_>, NetworkResponse>,
    isTemplate: bool,
    id: &str,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let result;
    if isTemplate {
        result = processGetTemplateProcess(id);
    } else {
        result = processGetProcessById(id);
    }

    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[named]
#[openapi]
#[get("/getFormById/<isTemplate>/<fetchId>/<formId>")]
pub fn getFormById(
    key: Result<JwToken<'_>, NetworkResponse>,
    isTemplate: bool,
    fetchId: &str,
    formId: &str,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let result;

    if isTemplate {
        result = processGetTemplateForm(fetchId, formId);
    } else {
        result = processGetFormByFormId(fetchId, formId);
    }

    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

//////////////////////
//// persist endpoints
///
#[named]
#[openapi]
#[post("/persistProcessForm", format = "json", data = "<process>")]
pub fn persistProcessForm(
    key: Result<JwToken<'_>, NetworkResponse>,
    process: Json<WrapupProcess>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    let username = token.0 .0.to_string();

    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", username), function_name!()],
    );

    let data: WrapupProcess = process.into_inner();
    let result = processPersistProcessForm(
        &username,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        data.processForm,
    );

    if result.is_err() {
        return Ok(Json(Some(result.err().unwrap())));
    }

    Ok(Json(None))
}

#[named]
#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    key: Result<JwToken<'_>, NetworkResponse>,
    patient: Json<WrapupPatient>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    let username = token.0 .0.to_string();

    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", username), function_name!()],
    );

    let data: WrapupPatient = patient.into_inner();
    let result = processPersistPatient(&username, data.isNew, data.patient);

    if result.is_err() {
        return Ok(Json(Some(result.err().unwrap())));
    }

    Ok(Json(None))
}
