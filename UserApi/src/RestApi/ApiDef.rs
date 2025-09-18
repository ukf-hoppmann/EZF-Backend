/// This module defines REST API endpoints for querying various entities in the EZF-Backend system.
///
/// # Endpoints
///
/// - `_getTableRowCountTest` / `_getTableRowCount`: Returns the row count for a specified table with optional filters and sorting.
/// - `_getPatientListTest` / `_getPatientList`: Retrieves a list of patients based on query parameters.
/// - `_getProcessListByIdTest` / `_getProcessListById`: Retrieves a list of processes associated with a patient ID.
/// - `_getProcessByIdTest` / `_getProcessById`: Retrieves a process or template process by its ID and template flag.
/// - `_getFormByIdTest` / `_getFormById`: Retrieves a form or template form by process/form IDs and template flag.
/// - `_getViewByProcessIdRowCountTest` / `_getViewByProcessIdRowCount`: Returns the row count for a view by process ID with optional filters and sorting.
/// - `_getViewByProcessIdTest` / `_getViewByProcessId`: Retrieves a view by process ID with optional filters and sorting.
///
/// # Common Features
///
/// - All endpoints require JWT authentication via the `JwToken` request guard.
/// - Logging is performed for user identity and query parameters for debugging purposes.
/// - Query parameters are accepted either as a structured form (`QuerySearch`) or as a raw string, depending on the endpoint.
/// - Internal endpoints (without `Test` suffix) are not included in the OpenAPI documentation.
/// - Test endpoints redirect to their corresponding internal endpoints with encoded query parameters.
/// - Error handling is performed for missing or invalid query parameters, returning appropriate `NetworkResponse` errors.
///
/// # Query Parameters
///
/// - Filtering, sorting, and pagination are supported via query parameters for list and view endpoints.
/// - Template flag and entity IDs are required for process and form retrieval endpoints.
///
/// # Dependencies
///
/// - Uses Rocket for HTTP routing.
/// - Uses Rocket Okapi for OpenAPI documentation.
/// - Uses Schemars for JSON schema derivation.
/// - Relies on helper functions for query parsing, logging, and entity retrieval.
///
/// # Types
///
/// - `QuerySearch`: Struct for test endpoints to capture query parameters.
/// - `JwToken`, `NetworkResponse`: Types for authentication and error handling.
/// - Entity types: `Form`, `PatientCore`, `Process`, `ViewByProcess`.
use crate::ApiHelper::{
    ApiCalls::{
        getProcessListByTemplate, processGetFormByFormId, processGetPatientList,
        processGetProcessById, processGetProcessListByPatientId, processGetTableCount,
        processGetTemplateForm, processGetTemplateProcess, processGetViewByProcessId,
        processGetViewByProcessIdRowCount,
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
    ViewByProcessCore::ViewByPatient,
};
use Infrastructure::MainSetup::MainConfigFactory;

#[derive(Default, FromForm, JsonSchema)]

pub struct QuerySearch {
    pub(crate) testparams: String,
}

#[openapi(
    tag = "Query: table={tablename}[&sortcols=first_name+desc[&filtercols=[first_name,last_name]][&first_name=contains+{xxx}+AND+contains+{xxx}][&last_name=blank+OR+contains+{xxx}][&startrow={x}][&endrow={y}]]]]"
)]
#[get("/_getTableRowCountTest?<query..>")]
pub fn _getTableRowCountTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;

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

    if query.is_some() {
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
    // }

    Ok(returnData)
}

#[openapi(
    tag = "Query: table={tablename}[&sortcols=first_name+desc[&filtercols=[first_name,last_name]][&first_name=contains+{xxx}+AND+contains+{xxx}][&last_name=blank+OR+contains+{xxx}][&startrow={x}][&endrow={y}]]]]"
)]
#[get("/_getPatientListTest?<query..>")]
pub fn _getPatientListTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;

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

    if query.is_some() {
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

#[openapi(tag = "Query: template=(true/false)[&pid={None/patientId}]")]
#[get("/_getProcessListByIdTest?<query..>")] // get former getProcessListByPatientId
pub fn _getProcessListByIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;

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
        &[
            &format!("\x1b[31m{}\x1b[0m", token.0 .0 .0),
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

#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}")]
#[get("/_getProcessByIdTest?<query..>")]
pub fn _getProcessByIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;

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

#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}")]
#[get("/_getFormByIdTest?<query..>")]
pub fn _getFormByIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;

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

#[openapi(
    tag = "Query: pid={processId}[&sortcols=first_name+desc[&filtercols=[first_name,last_name]][&first_name=contains+{xxx}+AND+contains+{xxx}][&last_name=blank+OR+contains+{xxx}][&startrow={x}][&endrow={y}]]]]"
)]
#[get("/_getViewByProcessIdRowCountTest?<query..>")]
pub fn _getViewByProcessIdRowCountTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;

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
        "{}/_getViewByProcessIdRowCount?query={}",
        baseUrlExtension,
        encoded.to_string()
    )))
}

#[named]
#[openapi(skip = true)] // This function is not documented in the OpenAPI spec, but is used internally
#[get("/_getViewByProcessIdRowCount?<query..>")]
pub fn _getViewByProcessIdRowCount(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<u32>>, NetworkResponse> {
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

    if query.is_some() {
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
    // }

    Ok(returnData)
}

#[openapi(
    tag = "Query: pid={processId}[&sortcols=first_name+desc[&filtercols=[first_name,last_name]][&first_name=contains+{xxx}+AND+contains+{xxx}][&last_name=blank+OR+contains+{xxx}][&startrow={x}][&endrow={y}]]]]"
)]
#[get("/_getViewByProcessIdTest?<query..>")]
pub fn _getViewByProcessIdTest(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: Option<QuerySearch>,
) -> Result<rocket::response::Redirect, NetworkResponse> {
    let _ = key?;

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
) -> Result<Json<Option<Vec<ViewByPatient>>>, NetworkResponse> {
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

    if query.is_some() {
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
        Err(_) => Json(None),
    };

    Ok(returnData)
}
