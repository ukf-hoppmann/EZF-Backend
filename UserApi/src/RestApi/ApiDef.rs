use crate::ApiHelper::{
    ApiCalls::{
        processGetFormByFormId, processGetProcessById, processGetProcessListByPatientId,
        processGetTemplateForm, processGetTemplateProcess,
    },
    RequestGuards::JWToken::{JwToken, NetworkResponse},
};
use function_name::named;
use rocket::{get, serde::json::Json};
use rocket_okapi::openapi;
use Common::{
    Helper::Functions::to_static_str,
    Net::{getUrlQueryValueByKey, UriQueryKey},
};
use Entities::Data::{FormCore::Form, ProcessCore::Process};

#[named]
#[openapi(tag = "Query: pid={patientId}")]
#[get("/_getProcessListById?<query..>")] // get former getProcessListByPatientId
pub fn _getProcessListById(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: &str,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let uri = to_static_str(query.to_string());
    let ref id = getUrlQueryValueByKey(uri, &UriQueryKey::PId.to_string())
        .ok_or_else(|| NetworkResponse::BadRequest("Missing patient ID parameter".to_string()))?;

    let result = processGetProcessListByPatientId(id);
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}")]
#[get("/_getProcessById?<query..>")]
pub fn _getProcessById(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: &str,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let uri = to_static_str(query.to_string());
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

    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}

#[named]
#[openapi(tag = "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}")]
#[get("/_getFormById?<query..>")]
pub fn _getFormById(
    key: Result<JwToken<'_>, NetworkResponse>,
    query: &str,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let token = key?;
    Common::Logging::Logger::Log::Dump(
        "User identity {} for rest api function: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0,), function_name!()],
    );

    let uri = to_static_str(query.to_string());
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

    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnData)
}
