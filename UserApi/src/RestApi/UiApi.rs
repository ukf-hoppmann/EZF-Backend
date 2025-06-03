use std::fs;

/// This module imports various API helper functions, entity wrappers, and request guards
/// used for handling REST API endpoints in the UserApi. The imported items include:
///
/// - API call processors for forms, patients, and processes.
/// - Entity wrappers for patients and processes.
/// - Request guards for API key, JWT token handling, and user authorization.
///
/// These imports facilitate the implementation of REST API logic by providing
/// reusable components for authentication, authorization, and data processing.
use crate::ApiHelper::{
    ApiCalls::{
        processGetFormByFormId, processGetPatientList, processGetProcessByPatientId,
        processGetProcessListByPatientId, processGetTemplateForm, processGetTemplateProcess,
        processGetTemplateProcessList, processPersistPatient, processPersistProcessForm,
        processProcessesTemplateLoader,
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
use serde_json::Value;
use Common::{Helper::Functions::getHomeDir, Logging::Logger::Log};
use Entities::Data::{FormData::Form, PatientCore::PatientCore, ProcessCore::Process};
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
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );
    let path = getHomeDir();
    let cargo_toml =
        fs::read_to_string(format!("{}/Cargo.toml", path)).expect("Unable to read Cargo.toml");
    let mut version = "unknown".to_string();
    for line in cargo_toml.lines() {
        if line.starts_with("version") {
            version = line
                .split('=')
                .nth(1)
                .unwrap_or("unknown")
                .trim()
                .replace('"', "");
            break;
        }
    }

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

#[named]
#[openapi]
#[post("/processtemplateloader", format = "json", data = "<template>")]
pub fn loadProcessTemplates(
    key: Result<JwToken<'_>, NetworkResponse>,
    template: Json<Value>,
) -> Result<Json<bool>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let data = template.into_inner();
    let success = processProcessesTemplateLoader(token.0 .0, &data);
    Ok(Json(success))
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

    let result = processGetPatientList();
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

    let result = processGetTemplateProcessList();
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

    let result = processGetProcessByPatientId(processValueId);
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
        result = processGetProcessByPatientId(id);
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
) -> Result<Json<bool>, NetworkResponse> {
    let token = key?;
    let username = token.0 .0.to_string();

    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", username), function_name!()],
    );

    let data: WrapupProcess = process.into_inner();
    let success = processPersistProcessForm(
        &username,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        data.processForm,
    );
    Ok(Json(success))
}

#[named]
#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    key: Result<JwToken<'_>, NetworkResponse>,
    patient: Json<WrapupPatient>,
) -> Result<Json<bool>, NetworkResponse> {
    let token = key?;
    let username = token.0 .0.to_string();

    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", username), function_name!()],
    );

    let data: WrapupPatient = patient.into_inner();
    let success = processPersistPatient(&username, data.isNew, data.patient);
    Ok(Json(success))
}
