/// # UiApi REST Endpoints
///
/// This module provides REST API endpoints for user interface interactions in the EZF-Backend.
/// It includes endpoints for authentication, authorization, logging, patient and process management,
/// and template handling. All endpoints use Rocket framework and are documented with OpenAPI.
///
/// ## Authentication & Authorization
/// - `getVersion`: Returns the backend service version.
/// - `getAuthorize`: Handles user authorization and redirects after login.
/// - `getRedirect`: Handles login redirection and sets authentication cookies.
/// - `getLoginUrl`: Returns the login URL for authentication.
/// - `getLogoutUrl`: Returns the logout URL for authentication.
/// - `getLogout`: Logs out the user and clears authentication cookies.
///
/// ## Logging
/// - `logMessageFromUi`: Receives and logs messages from the UI with specified log level.
///
/// ## Patient Endpoints
/// - `getPatientList`: Retrieves the list of patients for the authenticated user.
///
/// ## Process Endpoints
/// - `getTemplateProcessList`: Retrieves the list of template processes.
/// - `getTemplateProcess`: Retrieves a specific template process by ID.
/// - `getTemplateForm`: Retrieves a specific template form by process and form ID.
/// - `getProcessListByPatientId`: Retrieves the list of processes for a specific patient.
/// - `getProcessByProcessValueId`: Retrieves a process by its value ID.
/// - `getFormByProcessValueId`: Retrieves a form by process value ID and form ID.
/// - `getProcessById`: Retrieves a process by ID, supporting both template and non-template processes.
/// - `getFormById`: Retrieves a form by ID, supporting both template and non-template forms.
///
/// ## Persistence Endpoints
/// - `persistProcessTemplate`: Persists a process template to the database.
/// - `persistProcessForm`: Persists a process form to the database.
/// - `persistPatient`: Persists patient data to the database.
///
/// ## Miscellaneous
/// - `all_options`: Handles HTTP OPTIONS requests for CORS support.
///
/// ## Notes
/// - All endpoints require appropriate authentication and authorization.
/// - Logging is performed for each endpoint to track user interactions.
/// - Error handling is provided for persistence and data retrieval operations.
/// - The module leverages Rocket's request guards and OpenAPI documentation for robust API management.
use crate::ApiHelper::{
    ApiCalls::{
        getProcessListByTemplate, processGetFormByFormId, processGetPatientList,
        processGetProcessById, processGetProcessListByPatientId, processGetTemplateForm,
        processGetTemplateProcess, processLoader, processPersistPatient, processPersistProcessForm,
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
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
    );

    let _ = cookie;
    let mainConfig = MainConfigFactory::getConfig();
    let url = format!(
        "{}?firstName={}&lastName={}",
        mainConfig.redirectafterlogin, token.0 .1 .0, token.0 .1 .1
    );

    Ok(Redirector::to(url))
}

#[post("/redirect", format = "form", data = "<id_token>")]
pub fn getRedirect(id_token: &str, cookies: &CookieJar<'_>) -> Redirector {
    let mainConfig = MainConfigFactory::getConfig();
    let cookie = JwTokenFactory::Login(id_token, cookies, &mainConfig.oiaudienceid);
    if cookie.is_none() {
        let url = format!(
            "{}?firstName=Un&lastName=defined",
            mainConfig.redirectafterlogin
        );

        return Redirector::to(url);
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
    );

    let mut levelFilter = match Log::GetLevel(&level.to_lowercase()) {
        Some(levelFilter) => levelFilter,
        None => log::LevelFilter::Off,
    };

    let mut logMessage = format!(
        "\x1b[34mUX interaction by user\x1b[0m \x1b[31m{}\x1b[0m - {}",
        token.0 .0 .0.split_once(',').unwrap().0,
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
    );

    let mainConfig = MainConfigFactory::getConfig();
    JwTokenFactory::Logout(token.0 .0 .1, cookies, &mainConfig.oiaudienceid);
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
    );

    let userIdent = token.0 .0 .0.to_string();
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,),
            function_name!(),
        ],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
#[post("/persistProcessTemplate", format = "json", data = "<template>")]
pub fn persistProcessTemplate(
    key: Result<JwToken<'_>, NetworkResponse>,
    template: Json<serde_json::Value>,
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    let username = token.0 .0 .0.to_string();

    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", username), function_name!()],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
    );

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
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let token = key?;
    let username = token.0 .0 .0.to_string();

    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", username), function_name!()],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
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
    let username = token.0 .0 .0.to_string();

    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", username), function_name!()],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} {}\x1b[0m",
            token.0 .1 .0, token.0 .1 .1
        )],
    );

    let data: WrapupPatient = patient.into_inner();
    let result = processPersistPatient(&username, data.isNew, data.patient);

    if result.is_err() {
        return Ok(Json(Some(result.err().unwrap())));
    }

    Ok(Json(None))
}
