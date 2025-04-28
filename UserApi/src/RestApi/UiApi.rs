use crate::ApiHelper::{
    ApiCalls::{
        processGetFormByFormId, processGetLoginUrl, processGetLogoutUrl, processGetPatientList,
        processGetProcessByPatientId, processGetProcessListByPatientId, processGetTemplateForm,
        processGetTemplateProcess, processGetTemplateProcessList, processPersistProcessForm,
    },
    RequestGuards::{
        ApiKey::ApiKey,
        JWToken::{JwToken, NetworkResponse},
        JwTokenManager::JwTokenFactory,
        UserAuthorization::UserAuthorization,
    },
};
use rocket::{
    get,
    http::{Cookie, CookieJar, SameSite},
    options, post,
    response::Redirect,
    serde::json::Json,
};
use rocket_okapi::openapi;
use Entities::Data::{FormData::Form, PatientCore::PatientCore, ProcessCore::Process};

#[options("/<_..>")]
pub fn all_options() {}

#[post("/redirect", format = "form", data = "<id_token>")]
pub fn getRedirect(id_token: &str, cookies: &CookieJar<'_>) -> Redirect {
    let jwtResult = UserAuthorization::decoder(&String::from(id_token));
    if let Ok(jwt) = jwtResult.as_ref() {
        let sessionId = jwt.claims["sid"].as_str();
        if let Some(sid) = sessionId {
            cookies.add_private(
                Cookie::build(("sessionId", sid.to_string()))
                    .same_site(SameSite::Lax)
                    .build(),
            );
            JwTokenFactory::AddToken(sid, id_token);
        }
    }

    let mainConfig = crate::MainConfigFactory::getConfig();
    Redirect::to(mainConfig.redirectafterlogin)
}

#[openapi]
#[get("/getLoginUrl")]
pub fn getLoginUrl(_key: ApiKey<'_>) -> Json<String> {
    let loginUrl = processGetLoginUrl().to_string();
    Json(loginUrl)
}

#[openapi]
#[get("/getLogoutUrl")]
pub fn getLogoutUrl(key: Result<JwToken<'_>, NetworkResponse>) -> Result<Json<String>, NetworkResponse> {
    let _ = key?;
    Ok(Json(processGetLogoutUrl().to_string()))
}

#[openapi]
#[get("/getlogout")]
pub fn getLogout(
    key: Result<JwToken<'_>, NetworkResponse>,
    cookies: &CookieJar<'_>,
) -> Result<(), NetworkResponse> {
    let token = key?;
    cookies.remove_private("sessionId");
    let jwtResult = UserAuthorization::decoder(token.0);
    if let Ok(jwt) = jwtResult.as_ref() {
        let sessionId = jwt.claims["sid"].as_str();
        if let Some(sid) = sessionId {
            JwTokenFactory::RemoveToken(sid);
        }
    }
    Ok(())
}

/*
    This Api endpoint is used to get the patient list
*/
#[openapi]
#[get("/getPatientList")]
pub fn getPatientList(
    key: Result<JwToken<'_>, NetworkResponse>,
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    let _ = key?;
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
#[openapi]
#[get("/getTemplateProcessList")]
pub fn getTemplateProcessList(
    key: Result<JwToken<'_>, NetworkResponse>,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let _ = key?;
    let result = processGetTemplateProcessList();
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

#[openapi]
#[get("/getTemplateProcess/<processId>")]
pub fn getTemplateProcess(
    key: Result<JwToken<'_>, NetworkResponse>,
    processId: &str,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let _ = key?;
    let result = processGetTemplateProcess(processId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

#[openapi]
#[get("/getTemplateForm/<processId>/<formId>")]
pub fn getTemplateForm(
    key: Result<JwToken<'_>, NetworkResponse>,
    processId: &str,
    formId: &str,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let _ = key?;
    let result = processGetTemplateForm(processId, formId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

///////////////////
//// With patientId

#[openapi]
#[get("/getProcessListByPatientId/<patientId>")]
pub fn getProcessListByPatientId(
    key: Result<JwToken<'_>, NetworkResponse>,
    patientId: &str,
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let _ = key?;
    let result = processGetProcessListByPatientId(patientId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}
#[openapi]
#[get("/getProcessByProcessValueId/<processValueId>")]
pub fn getProcessByProcessValueId(
    key: Result<JwToken<'_>, NetworkResponse>,
    processValueId: &str,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let _ = key?;
    let result = processGetProcessByPatientId(processValueId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

#[openapi]
#[get("/getFormByProcessValueId/<processValueId>/<formId>")]
pub fn getFormByProcessValueId(
    key: Result<JwToken<'_>, NetworkResponse>,
    processValueId: &str,
    formId: &str,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let _ = key?;
    let result = processGetFormByFormId(processValueId, formId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    Ok(returnValue)
}

/// Combined endpoints

#[openapi]
#[get("/getProcessById/<isTemplate>/<id>")]
pub fn getProcessById(
    key: Result<JwToken<'_>, NetworkResponse>,
    isTemplate: bool,
    id: &str,
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let _ = key?;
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

#[openapi]
#[get("/getFormById/<isTemplate>/<fetchId>/<formId>")]
pub fn getFormById(
    key: Result<JwToken<'_>, NetworkResponse>,
    isTemplate: bool,
    fetchId: &str,
    formId: &str,
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let _ = key?;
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

#[openapi]
#[post(
    "/persistProcessForm/<processValueId>/<patientId>/<processId>",
    format = "json",
    data = "<form>"
)]
pub fn persistProcessForm(
    key: Result<JwToken<'_>, NetworkResponse>,
    processValueId: &str,
    patientId: &str,
    processId: &str,
    form: Json<Form>,
) -> Result<Json<bool>, NetworkResponse> {
    let _ = key?;
    let form_data: Form = form.into_inner();
    let processValueId: Option<&str> = match processValueId.to_lowercase().as_str() {
        "null" => None,
        "none" => None,
        "undefined" => None,
        "empty" => None,
        _ => Some(processValueId),
    };

    let success = processPersistProcessForm(processValueId, patientId, processId, form_data);
    Ok(Json(success))
}

#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(
    key: Result<JwToken<'_>, NetworkResponse>,
    patient: Json<PatientCore>,
) -> Result<Json<bool>, NetworkResponse> {
    let _ = key?;

    // let patient_data: PatientCore = patient.into_inner();
    println!("Persisting patient: {:?}", patient);
    // let success = processGetPatientList();
    Ok(Json(true))
}
