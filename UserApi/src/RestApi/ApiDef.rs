/// Defines REST API endpoints for querying and retrieving user-related data.
///
/// # Endpoints
///
/// - `_getTableRowCountTest` / `_getTableRowCount`: Returns the row count for a table based on query parameters.
/// - `_getPatientListTest` / `_getPatientList`: Retrieves a list of patients based on query parameters.
/// - `_getProcessListByIdTest` / `_getProcessListById`: Retrieves a list of processes for a given patient ID.
/// - `_getProcessByIdTest` / `_getProcessById`: Retrieves a process or template process by ID and template flag.
/// - `_getFormByIdTest` / `_getFormById`: Retrieves a form or template form by process/form ID and template flag.
/// - `_getViewByProcessIdTest` / `_getViewByProcessId`: Retrieves a view by process ID.
///
/// # Authentication
///
/// All endpoints require a valid JWT token for authentication, passed as a request guard.
///
/// # Query Parameters
///
/// Endpoints accept query parameters for filtering, sorting, and pagination. The parameters are encoded and passed as strings.
///
/// # Internal Functions
///
/// Functions with `skip = true` in their OpenAPI annotation are used internally and are not documented in the OpenAPI spec.
///
/// # Logging
///
/// Each endpoint logs user identity and query parameters for debugging and auditing purposes.
///
/// # Error Handling
///
/// Endpoints return `NetworkResponse::BadRequest` for missing or invalid parameters.
///
/// # Dependencies
///
/// Relies on helper functions for processing queries and retrieving data from the database.
use crate::ApiHelper::{
    ApiCalls::{
        processGetFormByFormId, processGetPatientList, processGetProcessById,
        processGetProcessListByPatientId, processGetTableCount, processGetTemplateForm,
        processGetTemplateProcess, processGetViewByProcessId,
    },
    RequestGuards::JWToken::{JwToken, NetworkResponse},
};
use function_name::named;
use rocket::{form::FromForm, get, serde::json::Json};
use rocket_okapi::openapi;
use schemars::JsonSchema;
use urlencoding::encode;
use Common::{Database::UriQueryKey, Helper::Functions::to_static_str, Net::getUrlQueryValueByKey};
use Entities::Data::{
    FormCore::Form, PatientCore::PatientCore, ProcessCore::Process,
    ViewByProcessCore::ViewByProcess,
};
use Infrastructure::MainSetup::MainConfigFactory;

#[derive(Default, FromForm, JsonSchema)]

pub struct QuerySearch {
    pub(crate) testparams: String,
}

#[named]
#[openapi(
    tag = "Query: table={tablename}[&sortcols=first_name+desc[&filtercols=[first_name,last_name]][&first_name=contains+{xxx}+AND+contains+{xxx}][&last_name=blank+OR+contains+{xxx}][&startrow={x}][&endrow={y}]]]]"
)]
#[get("/_getTableRowCountTest?<query..>")]
pub fn _getTableRowCountTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let testQuery = match query {
        Some(x) => Some(x.testparams),
        None => None,
    };

    let mainConfig = MainConfigFactory::getConfig();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let encoded = encode(to_static_str(testQuery.unwrap_or_default()));
    Ok(rocket::response::Redirect::to(format!(
        "{}/_getTableRowCount?query={}",
        baseUrlExtension,
        encoded.to_string()
    )))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/_getTableRowCount?<query..>")]
pub fn _getTableRowCount(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Table row count parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let userIdent = token.0 .0.to_string();
    let result = processGetTableCount(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };
    // }

    Ok(returnData)
}

#[named]
#[openapi(
    tag = "Query: table={tablename}[&sortcols=first_name+desc[&filtercols=[first_name,last_name]][&first_name=contains+{xxx}+AND+contains+{xxx}][&last_name=blank+OR+contains+{xxx}][&startrow={x}][&endrow={y}]]]]"
)]
#[get("/_getPatientListTest?<query..>")]
pub fn _getPatientListTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let testQuery = match query {
        Some(x) => Some(x.testparams),
        None => None,
    };

    let mainConfig = MainConfigFactory::getConfig();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let encoded = encode(to_static_str(testQuery.unwrap_or_default()));
    Ok(rocket::response::Redirect::to(format!(
        "{}/_getPatientList?query={}",
        baseUrlExtension,
        encoded.to_string()
    )))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally]
#[get("/_getPatientList?<query>")]
pub fn _getPatientList(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Patient list parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let userIdent = token.0 .0.to_string();
    let result = processGetPatientList(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[named]
#[openapi(tag = "Query: pid={patientId}")]
#[get("/_getProcessListByIdTest?<query..>")] // get former getProcessListByPatientId
pub fn _getProcessListByIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let testQuery = match query {
        Some(x) => Some(x.testparams),
        None => None,
    };

    let mainConfig = MainConfigFactory::getConfig();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let encoded = encode(to_static_str(testQuery.unwrap_or_default()));
    Ok(rocket::response::Redirect::to(format!(
        "{}/_getProcessListById?query={}",
        baseUrlExtension,
        encoded.to_string()
    )))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/_getProcessListById?<query..>")] // get former getProcessListByPatientId
pub fn _getProcessListById(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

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

        let ref id =
            getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string()).ok_or_else(|| {
                NetworkResponse::BadRequest("Missing patient ID parameter".to_string())
            })?;

        let result = processGetProcessListByPatientId(id);
        returnData = match result {
            Ok(data) => Json(Some(data)),
            Err(_) => Json(None),
        };
    }

    Ok(returnData)
}

#[named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}")]
#[get("/_getProcessByIdTest?<query..>")]
pub fn _getProcessByIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let testQuery = match query {
        Some(x) => Some(x.testparams),
        None => None,
    };

    let mainConfig = MainConfigFactory::getConfig();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let encoded = encode(to_static_str(testQuery.unwrap_or_default()));
    Ok(rocket::response::Redirect::to(format!(
        "{}/_getProcessById?query={}",
        baseUrlExtension,
        encoded.to_string()
    )))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/_getProcessById?<query..>")]
pub fn _getProcessById(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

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
#[get("/_getFormByIdTest?<query..>")]
pub fn _getFormByIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let testQuery = match query {
        Some(x) => Some(x.testparams),
        None => None,
    };

    let mainConfig = MainConfigFactory::getConfig();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let encoded = encode(to_static_str(testQuery.unwrap_or_default()));
    Ok(rocket::response::Redirect::to(format!(
        "{}/_getFormById?query={}",
        baseUrlExtension,
        encoded.to_string()
    )))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/_getFormById?<query..>")]
pub fn _getFormById(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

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
#[openapi(
    tag = "Query: pid={processId}[&sortcols=first_name+desc[&filtercols=[first_name,last_name]][&first_name=contains+{xxx}+AND+contains+{xxx}][&last_name=blank+OR+contains+{xxx}][&startrow={x}][&endrow={y}]]]]"
)]
#[get("/_getViewByProcessIdTest?<query..>")]
pub fn _getViewByProcessIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let testQuery = match query {
        Some(x) => Some(x.testparams),
        None => None,
    };

    let mainConfig = MainConfigFactory::getConfig();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let encoded = encode(to_static_str(testQuery.unwrap_or_default()));
    Ok(rocket::response::Redirect::to(format!(
        "{}/_getViewByProcessId?query={}",
        baseUrlExtension,
        encoded.to_string()
    )))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/_getViewByProcessId?<query..>")]
pub fn _getViewByProcessId(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<Vec<ViewByProcess>>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    if query.is_some() {
        Common::Logging::Logger::Log::Dump(
            "Form parameter setting: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&query.as_ref().unwrap()],
        );
    }

    let userIdent = token.0 .0.to_string();
    let result = processGetViewByProcessId(&userIdent, query.as_ref());
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}
